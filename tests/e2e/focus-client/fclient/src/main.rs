// Test client: a coloured window with an app id, driven by a command file.
// usage: fclient APPID RRGGBB CMDFILE LOGFILE [fullscreen] [token=XXXX]
use std::{fs, num::NonZeroU32, rc::Rc, time::{Duration, Instant}, io::Write};
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
  platform::{startup_notify::*, wayland::WindowAttributesExtWayland}, window::{Fullscreen, Window, WindowId, UserAttentionType, ActivationToken}};
struct App { w: Option<Rc<Window>>, ctx: Option<softbuffer::Context<Rc<Window>>>, surf: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
  appid: String, color: u32, cmd: String, log: String, fs: bool, tok: Option<String>, last: Instant, env_tok: bool }
fn lg(a:&App, s:&str){ let mut f=fs::OpenOptions::new().create(true).append(true).open(&a.log).unwrap(); writeln!(f,"[{}] {}",a.appid,s).unwrap(); }
impl ApplicationHandler for App {
  fn resumed(&mut self, el:&ActiveEventLoop){
    let mut at = Window::default_attributes().with_title(self.appid.clone()).with_name(self.appid.clone(), self.appid.clone());
    if self.fs { at = at.with_fullscreen(Some(Fullscreen::Borderless(None))); }
    if self.env_tok { if let Some(t)=el.read_token_from_env(){ lg(self,&format!("env token present {}","yes")); at=at.with_activation_token(t);} }
    if let Some(t)=self.tok.clone(){ at = at.with_activation_token(ActivationToken::from_raw(t)); }
    let w = Rc::new(el.create_window(at).unwrap());
    self.ctx = Some(softbuffer::Context::new(w.clone()).unwrap());
    self.surf = Some(softbuffer::Surface::new(self.ctx.as_ref().unwrap(), w.clone()).unwrap());
    self.w = Some(w);
    el.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(100)));
  }
  fn about_to_wait(&mut self, el:&ActiveEventLoop){
    el.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(100)));
    if self.last.elapsed() < Duration::from_millis(90) { return; } self.last=Instant::now();
    let Ok(c)=fs::read_to_string(&self.cmd) else {return}; if c.trim().is_empty(){return}
    let _=fs::write(&self.cmd,"");
    let Some(w)=self.w.clone() else {return};
    for line in c.lines(){ let line=line.trim(); lg(self,&format!("cmd {line}"));
      match line { "attention" => w.request_user_attention(Some(UserAttentionType::Critical)),
        "token" => { match w.request_activation_token(){Ok(s)=>lg(self,&format!("token requested {s:?}")),Err(e)=>lg(self,&format!("token err {e}"))} }
        "focus" => w.focus_window(),
        "quit" => el.exit(),
        "state" => lg(self,&format!("has_focus={}",w.has_focus())),
        _=>{} } }
  }
  fn window_event(&mut self, el:&ActiveEventLoop,_:WindowId, ev:WindowEvent){
    match ev {
      WindowEvent::CloseRequested => el.exit(),
      WindowEvent::KeyboardInput{event,..}=> lg(self,&format!("KEY {:?} {:?}",event.physical_key,event.state)),
      WindowEvent::MouseInput{state,..}=> lg(self,&format!("BUTTON {state:?}")),
      WindowEvent::Focused(f)=> lg(self,&format!("Focused({f})")),
      WindowEvent::ActivationTokenDone{serial,token}=> { lg(self,&format!("TOKEN {serial:?} {}",token.into_raw())); }
      WindowEvent::RedrawRequested | WindowEvent::Resized(_) => { if let (Some(w),Some(s))=(&self.w,&mut self.surf){ let sz=w.inner_size(); if let (Some(a),Some(b))=(NonZeroU32::new(sz.width),NonZeroU32::new(sz.height)){ s.resize(a,b).unwrap(); let mut buf=s.buffer_mut().unwrap(); buf.fill(self.color); buf.present().unwrap(); } } }
      _=>{} }
  }
}
fn main(){ let a:Vec<String>=std::env::args().collect();
  let mut app=App{w:None,ctx:None,surf:None,appid:a[1].clone(),color:u32::from_str_radix(&a[2],16).unwrap(),cmd:a[3].clone(),log:a[4].clone(),fs:a.iter().any(|x|x=="fullscreen"),
    tok:a.iter().find_map(|x|x.strip_prefix("token=").map(|s|s.to_string())),last:Instant::now(),env_tok:a.iter().any(|x|x=="envtoken")};
  EventLoop::new().unwrap().run_app(&mut app).unwrap(); }
