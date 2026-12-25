use std::time::{Duration,Instant};
use vanitty_term::alacritty_terminal::{index::{Line,Column,Point},vte::ansi::CursorShape,term::TermMode};
use vanitty_term::*;
fn main(){
 let a:Vec<String>=std::env::args().skip(1).collect();
 let mut s=Session::new(TermOptions{scrollback:100,cursor_shape:CursorShape::Block,cursor_blink:false,images:true},Size{cols:90,rows:30,cell_width:10,cell_height:20},|_|{});
 let env=[("TERM_PROGRAM","Vanitty"),("COLORTERM","truecolor")].iter().map(|(a,b)|(a.to_string(),Some(b.to_string()))).collect();
 s.start(SpawnOptions{program:a[1].clone(),args:a[2..].to_vec(),cwd:None,env}).unwrap();
 let show=|s:&Session|{let t=s.term().lock();let mut imgs=std::collections::BTreeSet::new();for l in 0..30{let r:String=(0..90).map(|c|{let cell=&t.grid()[Point::new(Line(l),Column(c))];if let Some(i)=image::image_cell(cell){imgs.insert(i.id);}if image::is_placeholder(cell.c){'#'}else{cell.c}}).collect();if !r.trim().is_empty(){println!("|{}",r.trim_end())}};println!("kitty={} images={:?}",t.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES),imgs);};
 let w=|ms|std::thread::sleep(Duration::from_millis(ms));
 let m=|c,a,sh|Modifiers{ctrl:c,alt:a,shift:sh};
 let key=|s:&Session,k:Key,m:Modifiers|{let mode=*s.term().lock().mode();let b=encode_key(&k,m,mode).unwrap();println!("send {:?}",String::from_utf8_lossy(&b));s.write(b);};
 if a[0]=="client"{
  let t0=Instant::now();
  loop{w(20);let t=s.term().lock();let ready=(0..30).any(|l|(0..86).any(|c|"READY".chars().enumerate().all(|(i,x)|t.grid()[Point::new(Line(l),Column(c+i))].c==x)));if ready||t0.elapsed().as_secs()>20{break}}
  w(200);show(&s);
  for (k,md) in [(Key::Enter,m(false,false,true)),(Key::Enter,m(false,false,false)),(Key::Char("c".into()),m(true,false,false)),(Key::Char("a".into()),m(false,true,false)),(Key::Escape,m(false,false,false)),(Key::Up,m(false,false,false)),(Key::Tab,m(false,false,true)),(Key::Backspace,m(true,false,false))]{key(&s,k,md);w(1000);}
  w(1500);
 }else{
  w(12000);show(&s);key(&s,Key::Up,m(false,false,false));w(1000);key(&s,Key::Enter,m(false,false,false));w(3000);show(&s);
  s.write("first");w(300);key(&s,Key::Enter,m(false,false,true));w(500);s.write("second");w(1500);show(&s);
  key(&s,Key::Char("c".into()),m(true,false,false));w(1500);show(&s);
 }
}
