use std::{fs,io,os::{fd::{AsRawFd,FromRawFd,OwnedFd},unix::fs::MetadataExt},path::{Path,PathBuf}};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Objetivo{Epic,Fortnite}
impl Objetivo{
 pub fn nombre(self)->&'static str{match self{Self::Epic=>"Epic Games Launcher",Self::Fortnite=>"Fortnite"}}
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Tipo{Epic,Fortnite,OtroJuego,Ninguno}
fn base(s:&str)->&str{s.rsplit(['/', '\\']).next().unwrap_or("")}
fn tipo(exe:&str,args:&[&str])->Tipo{
 let exe=base(exe.strip_suffix(" (deleted)").unwrap_or(exe));
 if exe=="EpicGamesLauncher" { return Tipo::Epic }
 if !matches!(exe,"wine64-preloader"|"wine-preloader"|"wine64"|"wine"){return Tipo::Ninguno}
 for a in args.iter().take(3){
  match base(a).to_ascii_lowercase().as_str(){
   "epicgameslauncher.exe"=>return Tipo::Epic,
   "fortniteclient-win64-shipping.exe"|"fortniteclient-win64-shipping_eac.exe"|
   "fortniteclient-win64-shipping_eac_eos.exe"|"fortniteclient-win64-shipping_be.exe"|
   "fortnitelauncher.exe"|"fortnitebootstrapper.exe"=>return Tipo::Fortnite,
   _=>{}
  }
 }
 if args.iter().any(|a|a.starts_with("-epicapp=")||*a=="-epicapp"){Tipo::OtroJuego}else{Tipo::Ninguno}
}
fn leer(p:&Path)->Tipo{
 let Ok(md)=p.metadata() else{return Tipo::Ninguno};
 if md.uid()!=unsafe{libc::geteuid()}{return Tipo::Ninguno}
 let (Ok(exe),Ok(args))=(fs::read_link(p.join("exe")),fs::read(p.join("cmdline"))) else{return Tipo::Ninguno};
 if args.is_empty(){return Tipo::Ninguno}
 let args=String::from_utf8_lossy(&args);
 tipo(&exe.to_string_lossy(),&args.split('\0').collect::<Vec<_>>())
}
fn lista()->impl Iterator<Item=(i32,PathBuf)>{
 fs::read_dir("/proc").into_iter().flatten().filter_map(|x|{let x=x.ok()?;let pid=x.file_name().to_str()?.parse().ok()?;Some((pid,x.path()))})
}
fn coincide(o:Objetivo,t:Tipo)->bool{matches!((o,t),(Objetivo::Epic,Tipo::Epic)|(Objetivo::Fortnite,Tipo::Fortnite))}
pub fn abierto(o:Objetivo)->bool{lista().any(|(_,p)|coincide(o,leer(&p)))}
pub fn otro_juego()->bool{lista().any(|(_,p)|leer(&p)==Tipo::OtroJuego)}
fn direccion_valida(addr:&str)->bool{
 addr.strip_prefix("0x").is_some_and(|s|!s.is_empty()&&s.len()<=16&&s.bytes().all(|b|b.is_ascii_hexdigit()))
}
pub fn ventana_visible(o:Objetivo)->Option<bool>{
 let salida=std::process::Command::new("hyprctl").args(["-j","clients"]).output().ok()?;
 if !salida.status.success(){return None}
 let datos:Vec<serde_json::Value>=serde_json::from_slice(&salida.stdout).ok()?;
 Some(datos.into_iter().any(|v|{
  let Some(pid)=v["pid"].as_i64().filter(|p|*p>1) else{return false};
  v["mapped"].as_bool()==Some(true)
   &&v["hidden"].as_bool()==Some(false)
   &&v["workspace"]["name"].as_str().is_some_and(|w| !w.starts_with("special:"))
   &&coincide(o,leer(&Path::new("/proc").join(pid.to_string())))
 }))
}
pub fn pedir_cierre_ventanas(o:Objetivo)->io::Result<usize>{
 use std::process::Command;
 let salida=Command::new("hyprctl").args(["-j","clients"]).output()?;
 if !salida.status.success(){return Err(io::Error::other("Hyprland no responde"))}
 let datos:Vec<serde_json::Value>=serde_json::from_slice(&salida.stdout).map_err(io::Error::other)?;
 let mut n=0;
 for v in datos{
  let Some(pid)=v["pid"].as_i64().filter(|p|*p>1) else{continue};
  let Some(addr)=v["address"].as_str().filter(|a|direccion_valida(a)) else{continue};
  if v["mapped"].as_bool()!=Some(true) || !coincide(o,leer(&Path::new("/proc").join(pid.to_string()))){continue}
  let cmd=format!("hl.dsp.window.close({{window = 'address:{addr}'}})");
  let salida=Command::new("hyprctl").args(["dispatch",&cmd]).output()?;
  if salida.status.success() && String::from_utf8_lossy(&salida.stdout).trim()=="ok"{n+=1;}
 }
 Ok(n)
}
pub fn juego()->bool{lista().any(|(_,p)|matches!(leer(&p),Tipo::Fortnite|Tipo::OtroJuego))}
fn abrir_fd(pid:i32)->io::Result<OwnedFd>{
 let n=unsafe{libc::syscall(libc::SYS_pidfd_open,pid,0u32)} as i32;
 if n<0{Err(io::Error::last_os_error())}else{Ok(unsafe{OwnedFd::from_raw_fd(n)})}
}
fn senal(fd:&OwnedFd,sig:i32)->io::Result<()>{
 let r=unsafe{libc::syscall(libc::SYS_pidfd_send_signal,fd.as_raw_fd(),sig,std::ptr::null::<libc::siginfo_t>(),0u32)};
 if r==0{Ok(())}else{let e=io::Error::last_os_error();if e.raw_os_error()==Some(libc::ESRCH){Ok(())}else{Err(e)}}
}
fn esperar(fd:&OwnedFd,ms:i32)->io::Result<bool>{
 let mut d=libc::pollfd{fd:fd.as_raw_fd(),events:libc::POLLIN,revents:0};
 let r=unsafe{libc::poll(&mut d,1,ms)};
 if r<0{Err(io::Error::last_os_error())}else{Ok(r>0)}
}
fn detener(fd:&OwnedFd)->io::Result<()>{
 senal(fd,libc::SIGTERM)?;
 if !esperar(fd,1200)?{senal(fd,libc::SIGKILL)?;if !esperar(fd,2000)?{return Err(io::Error::from(io::ErrorKind::TimedOut));}}
 Ok(())
}
pub fn pedir_cierre_epic()->io::Result<()>{
 for (pid,p) in lista().filter(|(_,p)|leer(p)==Tipo::Epic){
  let fd=match abrir_fd(pid){
   Ok(fd)=>fd,
   Err(e) if e.raw_os_error()==Some(libc::ESRCH)=>continue,
   Err(e)=>return Err(e),
  };
  if leer(&p)==Tipo::Epic{senal(&fd,libc::SIGTERM)?;}
 }
 Ok(())
}
pub fn cerrar(o:Objetivo)->Result<String,String>{
 use crate::i18n::tf;
 let mut vistos=0;
 for (pid,p) in lista().filter(|(_,p)|coincide(o,leer(p))){
  let fd=match abrir_fd(pid){
   Ok(fd)=>fd,
   Err(e) if e.raw_os_error()==Some(libc::ESRCH)=>continue,
   Err(_)=>return Err(tf("No se pudo cerrar {} de forma segura.",&[o.nombre()])),
  };
  if !coincide(o,leer(&p)){continue}
  vistos+=1;
  detener(&fd).map_err(|_|tf("No se pudo cerrar {} de forma segura.",&[o.nombre()]))?;
 }
 if abierto(o){return Err(tf("{} sigue abierto.",&[o.nombre()]))}
 Ok(tf(if vistos==0{"{} ya estaba cerrado."}else{"{} se ha cerrado."},&[o.nombre()]))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn solo_acepta_direcciones_estrictas(){
  assert!(direccion_valida("0x5ba87"));
  for x in ["", "0x", "active", "0x4'","0x99;otro"]{assert!(!direccion_valida(x));}
 }
 #[test]fn detecta_solo_objetivos(){
  assert!(tipo("/usr/bin/EpicGamesLauncher",&[])==Tipo::Epic);
  assert!(tipo("/usr/bin/wine64-preloader",&[r"C:\Games\FortniteClient-Win64-Shipping_EAC_EOS.exe"])==Tipo::Fortnite);
  assert!(tipo("/bin/bash",&["-c","FortniteClient-Win64-Shipping.exe"])==Tipo::Ninguno);
  assert!(tipo("/usr/bin/wine",&["Otro.exe","-epicapp=demo"])==Tipo::OtroJuego);
 }
 #[test]fn senal_solo_al_proceso_de_prueba(){
  let mut uno=std::process::Command::new("sleep").arg("8").spawn().unwrap();
  let mut dos=std::process::Command::new("sleep").arg("8").spawn().unwrap();
  let res=detener(&abrir_fd(uno.id()as i32).unwrap());
  let quedo_vivo=dos.try_wait().unwrap().is_none();
  let _=dos.kill();let _=dos.wait();let _=uno.wait();
  assert!(res.is_ok()&&quedo_vivo);
 }
}
