use std::time::{Duration,Instant};
use vanitty_term::alacritty_terminal::{index::{Line,Column,Point},vte::ansi::CursorShape};
use vanitty_term::*;
fn main(){
 for args in [vec!["where.exe"],vec!["cmd.exe","/c","exit 3"],vec!["ssh.exe","-o","BatchMode=yes","nosuch.invalid"],vec!["where.exe","nosuch"]]{ for i in 0..4{
  let (tx,rx)=std::sync::mpsc::channel();
  let mut s=Session::new(TermOptions{scrollback:100,cursor_shape:CursorShape::Block,cursor_blink:false,images:true},Size{cols:90,rows:30,cell_width:10,cell_height:20},move|e|{let _=tx.send(e);});
  let t=Instant::now();
  s.start(SpawnOptions{program:args[0].into(),args:args[1..].iter().map(|a|a.to_string()).collect(),cwd:None,env:Default::default()}).unwrap();
  let spawned=t.elapsed(); let mut end=None;
  while let Ok(e)=rx.recv_timeout(Duration::from_secs(5)){ if let Event::Exit(c)=e{end=Some((c,t.elapsed()));break} s.take_wakeup(); }
  let g=s.term().lock();let text:String=(0..3).map(|l|(0..60).map(|c|g.grid()[Point::new(Line(l),Column(c))].c).collect::<String>().trim_end().to_owned()+"/").collect();
  println!("{args:?} #{i} spawned {spawned:?} exit {end:?} {text}");
 }}
}
