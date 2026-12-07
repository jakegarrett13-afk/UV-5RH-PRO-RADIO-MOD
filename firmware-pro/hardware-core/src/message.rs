//! Bounded TEXT payloads and a tagged device ID in the existing boot-label field.
pub const ID_MAX: usize = 12;
const TAG: &[u8;3]=b"ID\x01";
pub const QUICK_DEFAULTS:[&[u8];10]=[
    b"COPY THAT",b"YES",b"NO",b"ARE YOU OK?",b"ALL OK HERE",b"ON MY WAY",
    b"ARRIVED SAFE",b"WHERE ARE YOU?",b"STAY PUT, I'M COMING TO YOU",b"EMERGENCY! NEED HELP NOW",
];
pub fn quick(index:usize,record:&[u8],out:&mut[u8])->usize {
    let Some(default)=QUICK_DEFAULTS.get(index) else {return 0;};
    let src=if record.len()>=52 && record[0]==b'Q' && record[1]<=50 {
        &record[2..2+record[1] as usize]
    } else {default};
    let n=src.len().min(out.len());
    for (d,&s) in out[..n].iter_mut().zip(&src[..n]) {*d=if (0x20..0x7f).contains(&s) {s} else {b'?'};}
    n
}

pub fn device_id(raw: &[u8]) -> &[u8] {
    if raw.len()!=16 || &raw[..3]!=TAG { return &[]; }
    let n=raw[3] as usize;
    if n>ID_MAX || !raw[4..4+n].iter().all(|b| (0x21..=0x7e).contains(b)) { return &[]; }
    &raw[4..4+n]
}

pub fn encode_id(id: &[u8]) -> Option<[u8;16]> {
    if id.len()>ID_MAX || !id.iter().all(|b| (0x21..=0x7e).contains(b)) { return None; }
    let mut out=[0;16]; out[..3].copy_from_slice(TAG); out[3]=id.len() as u8;
    out[4..4+id.len()].copy_from_slice(id); Some(out)
}

pub struct IdEditor {pub text:[u8;ID_MAX],pub len:usize,key:u8,index:usize,at:u32,lower:bool}
impl IdEditor {
    pub fn new(raw:&[u8])->Self {
        let id=device_id(raw); let mut text=[0;ID_MAX]; text[..id.len()].copy_from_slice(id);
        Self {text,len:id.len(),key:255,index:0,at:0,lower:false}
    }
    pub fn digit(&mut self,digit:u8,now:u32) {
        const KEYS:[&[u8];10]=[b"0",b".-_1",b"ABC2",b"DEF3",b"GHI4",b"JKL5",b"MNO6",b"PQRS7",b"TUV8",b"WXYZ9"];
        let Some(set)=KEYS.get(digit as usize) else {return;};
        if self.key==digit && self.len>0 && now.wrapping_sub(self.at)<10_000 {
            self.index=(self.index+1)%set.len();
        } else {
            if self.len==ID_MAX {return;}
            self.len+=1; self.index=0;
        }
        let c=set[self.index]; self.text[self.len-1]=if self.lower {c.to_ascii_lowercase()} else {c};
        self.key=digit; self.at=now;
    }
    pub fn backspace(&mut self) {self.len=self.len.saturating_sub(1); self.advance();}
    pub fn advance(&mut self) {self.key=255;}
    pub fn toggle_case(&mut self) {
        self.lower = !self.lower;
        self.advance();
    }
    pub fn encoded(&self)->[u8;16] {encode_id(&self.text[..self.len]).unwrap_or([0;16])}
}

#[derive(Debug,PartialEq,Eq)]
pub enum Error { NoFix, TooLong, Invalid }

struct Writer<'a> { out: &'a mut [u8], len:usize }
impl Writer<'_> {
    fn bytes(&mut self,s:&[u8])->Result<(),Error> {
        let end=self.len.checked_add(s.len()).ok_or(Error::TooLong)?;
        let dst=self.out.get_mut(self.len..end).ok_or(Error::TooLong)?;
        dst.copy_from_slice(s); self.len=end; Ok(())
    }
    fn coordinate(&mut self,e7:i32)->Result<(),Error> {
        if e7<0 { self.bytes(b"-")?; }
        let v=e7.unsigned_abs()/100;
        let mut digits=[b'0';8]; let mut n=0; let mut whole=v/100_000;
        loop { digits[n]=b'0'+(whole%10) as u8; n+=1; whole/=10; if whole==0 {break;} }
        for c in digits[..n].iter().rev() { self.bytes(&[*c])?; }
        self.bytes(b".")?;
        let mut divisor=10_000;
        while divisor>0 { self.bytes(&[b'0'+((v/divisor)%10) as u8])?; divisor/=10; }
        Ok(())
    }
}

/// `position` must come from a fresh live GPS snapshot, never manual observer settings.
pub fn prepare(body:&[u8], location:bool, position:Option<(i32,i32)>, id_raw:&[u8], out:&mut[u8])->Result<usize,Error> {
    let mut w=Writer {out,len:0};
    if location {
        let (lat,lon)=position.ok_or(Error::NoFix)?;
        if !(-900_000_000..=900_000_000).contains(&lat) || !(-1_800_000_000..=1_800_000_000).contains(&lon) {return Err(Error::Invalid);}
        w.bytes(b"GPS ")?; w.coordinate(lat)?; w.bytes(b",")?; w.coordinate(lon)?;
    } else {
        if body.is_empty() || !body.iter().all(|b| (0x20..=0x7e).contains(b)) {return Err(Error::Invalid);}
        w.bytes(body)?;
    }
    let id=device_id(id_raw);
    if !id.is_empty() { w.bytes(b" -")?; w.bytes(id)?; }
    Ok(w.len)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_preserve_case_and_wire_limit() {
        let id=encode_id(b"Jake").unwrap(); let mut out=[0;50];
        let n=prepare(b"Hi",false,None,&id,&mut out).unwrap(); assert_eq!(&out[..n],b"Hi -Jake");
        let n=prepare(&[b'A';44],false,None,&id,&mut out).unwrap(); assert_eq!(n,50);
        assert_eq!(prepare(&[b'A';45],false,None,&id,&mut out),Err(Error::TooLong));
        let n=prepare(b"Hi",false,None,&encode_id(b"").unwrap(),&mut out).unwrap(); assert_eq!(&out[..n],b"Hi");
        assert!(device_id(b"OLD BOOT LABEL!!").is_empty());
        assert!(encode_id(b"a very long id").is_none()); assert!(encode_id(b"bad\n").is_none());
    }
    #[test]
    fn location_is_live_signed_bounded_and_signed_once() {
        let id=encode_id(b"Jake").unwrap(); let mut out=[0;50];
        assert_eq!(prepare(b"",true,None,&id,&mut out),Err(Error::NoFix));
        for ((lat,lon),expected) in [((371234567,-1221234567),&b"GPS 37.12345,-122.12345 -Jake"[..]),
            ((-900000000,1800000000),&b"GPS -90.00000,180.00000 -Jake"[..]),((0,0),&b"GPS 0.00000,0.00000 -Jake"[..])] {
            let n=prepare(b"",true,Some((lat,lon)),&id,&mut out).unwrap(); assert_eq!(&out[..n],expected);
        }
        assert_eq!(prepare(b"",true,Some((900000001,0)),&id,&mut out),Err(Error::Invalid));
    }
    #[test]
    fn id_multitap_case_backspace_clear_and_clock_wrap() {
        let mut e=IdEditor::new(&[]);
        e.digit(5,u32::MAX-100); // J
        e.toggle_case(); e.digit(2,100); // a
        e.digit(5,200); e.digit(5,300); // k
        e.digit(3,400); e.digit(3,500); // e
        assert_eq!(device_id(&e.encoded()),b"Jake");
        e.backspace(); assert_eq!(&e.text[..e.len],b"Jak");
        for _ in 0..3 {e.backspace();} assert!(device_id(&e.encoded()).is_empty());
        for i in 0..20 {e.advance();e.digit(9,i);} assert_eq!(e.len,12);
    }
    #[test]
    fn all_ten_existing_quick_records_remain_unchanged_and_bounded() {
        let mut out=[0;50]; let mut record=[255;52];
        for (i,default) in QUICK_DEFAULTS.iter().enumerate() {let n=quick(i,&record,&mut out); assert_eq!(&out[..n],*default);}
        record[0]=b'Q';record[1]=3;record[2..5].copy_from_slice(b"A\nZ");
        assert_eq!(quick(0,&record,&mut out),3);assert_eq!(&out[..3],b"A?Z");
        record[1]=0;assert_eq!(quick(0,&record,&mut out),0);
        assert_eq!(quick(10,&record,&mut out),0);
    }
}
