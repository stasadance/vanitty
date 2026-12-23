//! Runs the updater against releases signed and described by the same xtask
//! code the Release workflow uses, served from this process.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use minisign::{KeyPair, SecretKey};

use super::*;
use crate::fsutil::test_support::Scratch;

const NEW: &str = "26.12.4";

fn key_pair() -> (String, SecretKey) {
    let pair = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
    let public = pair.pk.to_box().unwrap().into_string();
    (STANDARD.encode(public), pair.sk)
}

/// Serves `files` by path until the test ends, and returns the base URL.
fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = BufReader::new(stream);
            let mut request = String::new();
            let mut line = String::new();
            while stream.read_line(&mut line).is_ok_and(|n| n > 2) {
                request.push_str(&line);
                line.clear();
            }
            let path = request.split(' ').nth(1).unwrap_or_default();
            let (status, body) = files
                .get(path)
                .map_or(("404 Not Found", &[][..]), |b| ("200 OK", b));
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.get_mut().write_all(head.as_bytes());
            let _ = stream.get_mut().write_all(body);
        }
    });
    url
}

struct Release {
    /// Announced in `latest.json`.
    version: &'static str,
    package: Vec<u8>,
    signature: String,
}

fn package() -> Vec<u8> {
    b"\x7fELF a new vanitty".to_vec()
}

fn release(key: &SecretKey) -> Release {
    Release {
        version: NEW,
        package: package(),
        signature: xtask::sign::signature_of(&package(), "x", NEW, key).unwrap(),
    }
}

/// An updater for an `AppImage` at 26.12.3, with `release` published.
fn updater(release: &Release, public_key: &str, file: PathBuf) -> Updater {
    let installation = Installation::AppImage(file);
    let base = serve(HashMap::from([(
        "/package".into(),
        release.package.clone(),
    )]));
    let manifest = serde_json::json!({
        "version": release.version,
        "platforms": {
            installation.target(): { "signature": release.signature, "url": format!("{base}/package") }
        }
    });
    let base = serve(HashMap::from([(
        "/latest.json".into(),
        manifest.to_string().into_bytes(),
    )]));
    Updater {
        manifest_url: format!("{base}/latest.json"),
        public_key: public_key.into(),
        current: Version::new(26, 12, 3),
        installation,
        https_only: false,
    }
}

fn check(release: &Release, public_key: &str) -> Result<Option<Update>, UpdateError> {
    updater(release, public_key, PathBuf::new()).check()
}

#[test]
fn downloads_and_installs_a_newer_version() {
    let s = Scratch::new("update");
    let file = s.file("Vanitty.AppImage");
    let (public, secret) = key_pair();
    let update = updater(&release(&secret), &public, file.clone())
        .check()
        .unwrap()
        .unwrap();
    assert_eq!(update.version(), NEW);
    assert_ne!(std::fs::read(&file).unwrap(), package());
    update.install_on_quit().unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), package());
}

#[test]
fn ignores_the_same_and_older_versions() {
    let (public, secret) = key_pair();
    for version in ["26.12.3", "26.12.2", "26.11.30", "v25.1.99"] {
        let old = Release {
            version,
            signature: xtask::sign::signature_of(&package(), "x", version, &secret).unwrap(),
            ..release(&secret)
        };
        assert!(check(&old, &public).unwrap().is_none(), "{version}");
    }
}

#[test]
fn refuses_unsigned_and_wrongly_signed_packages() {
    let (public, secret) = key_pair();
    let (_, other) = key_pair();
    let good = release(&secret);
    let bad = [
        ("no signature", String::new()),
        ("not base64", "?".into()),
        ("not minisign", STANDARD.encode("hello")),
        ("another key", release(&other).signature),
        (
            "another file",
            xtask::sign::signature_of(b"\x7fELF other", "x", NEW, &secret).unwrap(),
        ),
        // An old package announced as a new version.
        (
            "another version",
            xtask::sign::signature_of(&package(), "x", "26.12.1", &secret).unwrap(),
        ),
        ("edited comment", {
            let text = String::from_utf8(STANDARD.decode(&good.signature).unwrap()).unwrap();
            STANDARD.encode(text.replace("file:x", "file:y"))
        }),
    ];
    for (name, signature) in bad {
        let release = Release {
            signature,
            ..release(&secret)
        };
        assert!(
            matches!(check(&release, &public), Err(UpdateError::Signature(_))),
            "{name}"
        );
    }
    let changed = Release {
        package: b"\x7fELF malware".to_vec(),
        ..good
    };
    assert!(matches!(
        check(&changed, &public),
        Err(UpdateError::Signature(_))
    ));
}

#[test]
fn refuses_signatures_without_a_version() {
    let (public, secret) = key_pair();
    let signed = minisign::sign(None, &secret, &package()[..], Some("file:x"), None).unwrap();
    let release = Release {
        signature: STANDARD.encode(signed.into_string()),
        ..release(&secret)
    };
    assert!(matches!(
        check(&release, &public),
        Err(UpdateError::Signature(_))
    ));
}

#[test]
fn refuses_other_kinds_of_packages() {
    let (public, secret) = key_pair();
    let deb = b"!<arch>\ndebian-binary".to_vec();
    let release = Release {
        version: NEW,
        signature: xtask::sign::signature_of(&deb, "x", NEW, &secret).unwrap(),
        package: deb,
    };
    assert!(matches!(
        check(&release, &public),
        Err(UpdateError::WrongFormat)
    ));
}

#[test]
fn reports_broken_manifests() {
    let (public, secret) = key_pair();
    let unversioned = Release {
        version: "latest",
        ..release(&secret)
    };
    assert!(matches!(
        check(&unversioned, &public),
        Err(UpdateError::Manifest(_))
    ));
    let mut missing = updater(&release(&secret), &public, PathBuf::new());
    missing.installation = Installation::Nsis;
    assert!(matches!(missing.check(), Err(UpdateError::Manifest(_))));
    missing.manifest_url.push('x');
    assert!(matches!(missing.check(), Err(UpdateError::Download(_))));
}

#[test]
fn only_https_outside_tests() {
    let (public, secret) = key_pair();
    let mut updater = updater(&release(&secret), &public, PathBuf::new());
    updater.https_only = true;
    assert!(matches!(updater.check(), Err(UpdateError::Download(_))));
}

/// The manifest xtask writes has a package for every kind of installation the
/// releases are built for.
#[test]
fn the_release_manifest_covers_every_installation() {
    let s = Scratch::new("manifest");
    for package in xtask::manifest::PACKAGES {
        let name = format!("{}.sig", package.file_name(NEW));
        std::fs::write(s.path().join(name), "sig").unwrap();
    }
    let date = "2026-12-23T00:00:00Z";
    xtask::manifest::write(s.path(), NEW, "https://example.com/v/", date).unwrap();
    let text = std::fs::read_to_string(s.path().join("latest.json")).unwrap();
    let manifest: Manifest = serde_json::from_str(&text).unwrap();
    let path = PathBuf::new;
    let kinds = [
        Installation::AppImage(path()),
        Installation::Deb(path()),
        Installation::Rpm(path()),
        Installation::Nsis,
        Installation::Msi,
        Installation::App(path()),
    ];
    for kind in kinds {
        let target = kind.target().replace("aarch64", "x86_64");
        let package = &manifest.platforms[&target];
        assert_eq!(package.signature, "sig");
        assert!(package.url.starts_with("https://example.com/v/Vanitty"));
    }
    assert!(manifest.platforms.contains_key("darwin-aarch64-app"));
}

/// The published release passes with the built-in key.
#[test]
#[ignore = "downloads the latest release"]
fn accepts_the_published_release() {
    for installation in [
        Installation::AppImage(PathBuf::new()),
        Installation::Deb(PathBuf::new()),
        Installation::Rpm(PathBuf::new()),
        Installation::Nsis,
        Installation::Msi,
        Installation::App(PathBuf::new()),
    ] {
        let updater = Updater {
            manifest_url: MANIFEST_URL.into(),
            public_key: signature::PUBLIC_KEY.into(),
            current: Version::new(1, 0, 0),
            installation,
            https_only: true,
        };
        assert!(updater.check().unwrap().is_some());
    }
}
