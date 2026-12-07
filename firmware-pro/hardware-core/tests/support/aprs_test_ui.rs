use core::fmt::Write;
use embedded_graphics::{pixelcolor::{Rgb565,raw::RawU16},prelude::*};
pub(crate) const SCREEN_W:i32=160;
pub(crate) const SCREEN_H:i32=128;
#[derive(Clone,Copy,PartialEq)]
pub struct TextBuf<const N:usize>{bytes:[u8;N],len:usize}
impl<const N:usize> TextBuf<N>{pub fn new()->Self{Self{bytes:[0;N],len:0}}pub fn as_str(&self)->&str{ascii_str(&self.bytes[..self.len])}}
impl<const N:usize> Write for TextBuf<N>{fn write_str(&mut self,s:&str)->core::fmt::Result{let n=s.len().min(N-self.len);self.bytes[self.len..self.len+n].copy_from_slice(&s.as_bytes()[..n]);self.len+=n;Ok(())}}
pub fn ascii_str(b:&[u8])->&str{core::str::from_utf8(b).unwrap_or("")}
#[allow(clippy::chunks_exact_to_as_chunks)] // Existing renderer, shared unchanged.
#[path="../../../radio/src/ui/backdrop.rs"] mod backdrop;
#[path="../../../radio/src/ui/theme.rs"] mod theme;
#[path="../../../radio/src/ui/list.rs"] mod list;
#[path="../../../radio/src/ui/aprs.rs"] mod aprs_ui;
use list::{draw_list,Cache,ListSource};
struct Screen(Vec<u16>);
impl OriginDimensions for Screen{fn size(&self)->Size{Size::new(160,128)}}
impl DrawTarget for Screen {
    type Color=Rgb565;type Error=core::convert::Infallible;
    fn draw_iter<I:IntoIterator<Item=Pixel<Rgb565>>>(&mut self,pixels:I)->Result<(),Self::Error>{for Pixel(p,c) in pixels{if (0..160).contains(&p.x)&&(0..128).contains(&p.y){self.0[p.y as usize*160+p.x as usize]=RawU16::from(c).into_inner();}}Ok(())}
}
fn shot(screen:&Screen,name:&str){
    let out=std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"),"/../../artifacts/radio-0.14/screens"));std::fs::create_dir_all(&out).unwrap();
    let mut bytes=b"P6\n160 128\n255\n".to_vec();
    for &p in &screen.0{bytes.extend_from_slice(&[(((p>>11)&31)*255/31)as u8,(((p>>5)&63)*255/63)as u8,((p&31)*255/31)as u8]);}
    std::fs::write(out.join(format!("{name}.ppm")),bytes).unwrap();
}
pub fn exercise(app:&mut crate::App){
    app.aprs=crate::actual::State::new(Default::default());
    let mut screen=Screen(vec![0;160*128]);let mut cache=Cache::new();
    for row in 0..crate::actual::ROWS {
        app.aprs.index=row;aprs_ui::draw(&mut screen,app,&mut cache);let incremental=screen.0.clone();
        aprs_ui::draw(&mut screen,app,&mut Cache::new());assert_eq!(incremental,screen.0,"APRS row {row} redraw");
        if row==0||row==9{shot(&screen,&format!("aprs_row{row}"));}
    }
    for index in [2,3,4]{
        app.aprs.index=index;crate::press(app,crate::KeyId::Menu);aprs_ui::draw(&mut screen,app,&mut cache);
        shot(&screen,match index{2=>"aprs_frequency",3=>"aprs_device_id",_=>"aprs_callsign"});
        crate::press(app,crate::KeyId::Up);aprs_ui::draw(&mut screen,app,&mut cache);let incremental=screen.0.clone();
        aprs_ui::draw(&mut screen,app,&mut Cache::new());assert_eq!(incremental,screen.0);
        crate::press(app,crate::KeyId::Exit);
    }
    struct Launcher<'a,'b>(&'a mut crate::App<'b>,bool);
    impl ListSource for Launcher<'_,'_>{
        fn row_count(&mut self)->usize{6}
        fn read_flash(&mut self,a:u32,b:&mut[u8]){self.0.storage.read_raw(a,b);}
        fn label(&mut self,i:usize,w:&mut dyn Write){let _=w.write_str(pro_hardware_core::launcher::items(self.1)[i].0);}
    }
    for apps in [false,true]{
        draw_list(&mut screen,if apps{"APPS"}else{"MENU"},&mut Launcher(app,apps),0,false,&mut Cache::new());
        shot(&screen,if apps{"apps_menu"}else{"main_menu"});
    }
}
