#![cfg_attr(windows,no_std)]
#![cfg_attr(windows,no_main)]

fn number(s:&[u16])->Option<u32>{
    if s.is_empty(){return None}
    let mut n=0u32;
    for &c in s {
        if !(48..=57).contains(&c){return None}
        n=n.checked_mul(10)?.checked_add((c-48) as u32)?;
    }
    Some(n)
}
#[cfg(test)]
fn key(s:&[u16])->Option<u32>{
    match s {
        [37..=40] => None,
        [c @ (65..=90|48..=57)] => Some(*c as u32),
        [97..=122] => Some(s[0] as u32-32),
        [70|102,rest @ ..] => number(rest).filter(|n|(1..=24).contains(n)&&*n!=12).map(|n|111+n),
        [85|117,80|112]|[8593] => Some(38),
        [68|100,79|111,87|119,78|110]|[8595] => Some(40),
        [76|108,69|101,70|102,84|116]|[8592] => Some(37),
        [82|114,73|105,71|103,72|104,84|116]|[8594] => Some(39),
        _=>None
    }
}
#[cfg(test)]
#[test]
fn parsing(){
    for (s,k) in [("F6",117),("f7",118),("UP",38),("down",40),("Left",37),("RIGHT",39),("a",65),("0",48),("F12",0),("F0",0),("F25",0),("",0)] {
        assert_eq!(key(&s.encode_utf16().collect::<Vec<_>>()).unwrap_or(0),k);
    }
    assert_eq!(number(&[49,48,48]),Some(100));
    assert_eq!(number(&[57;16]),None);
}

#[cfg(test)]
fn action(s:&[u16])->Option<u32>{
    let names = [("LMB",1),("RMB",2),("MMB",4),("X1",5),("X2",6),
        ("SPACE",32),("ENTER",13),("TAB",9),("ESC",27),("BACKSPACE",8),
        ("DELETE",46),("INSERT",45),("HOME",36),("END",35),("PGUP",33),("PGDN",34),("F12",123)];
    for (name,k) in names {
        if s.iter().copied().eq(name.encode_utf16()){return Some(k)}
    }
    key(s)
}
fn interval(s:&[u16],commit:bool)->Option<u32>{
    if s.is_empty(){return commit.then_some(10)}
    let mut v=0u32;
    for &c in s{
        if !(48..=57).contains(&c){return Some(10)}
        v=(v*10+u32::from(c-48)).min(1000000);
    }
    if !commit && s.len()==1 && v>0{return None}
    Some(v.max(10))
}
fn events(k:u32)->[Input;2]{
    let (flags,data)=match k{1=>(2,0),2=>(8,0),4=>(32,0),5|6=>(128,k-4),_=>(0,0)};
    if flags!=0{
        let d=Input{kind:0,pad:0,x:0,y:0,data,flags,time:0,extra:0};
        return [d,Input{flags:flags*2,..d}]
    }
    // On x64 the KEYBDINPUT union member starts at offset 8.
    // Its VK and flags occupy the x and y slots of MOUSEINPUT.
    let d=Input{kind:1,pad:0,x:k as i32,y:matches!(k,33..=40|45|46) as i32,data:0,flags:0,time:0,extra:0};
    [d,Input{y:d.y|2,..d}]
}
#[cfg(test)]
#[test]
fn actions(){
    assert_eq!(core::mem::size_of::<Input>(),40);
    assert_eq!(core::mem::offset_of!(Input,x),8);
    for (name,k,flag) in [("LMB",1,2),("RMB",2,8),("MMB",4,32),("X1",5,128),("X2",6,128)]{
        assert_eq!(action(&name.encode_utf16().collect::<Vec<_>>()),Some(k));
        let [d,u]=events(k);
        assert_eq!((d.flags,u.flags,d.data),(flag,flag*2,k.saturating_sub(4)));
    }
    for (name,k,ext) in [("A",65,0),("SPACE",32,0),("LEFT",37,1),("F12",123,0)]{
        assert_eq!(action(&name.encode_utf16().collect::<Vec<_>>()),Some(k));
        let [d,u]=events(k);
        assert_eq!((d.kind,d.x,d.y,u.y),(1,k as i32,ext,ext|2));
    }
}
#[cfg(test)]
#[test]
fn timing(){
    for (s,v) in [("",10),("0",10),("9",10),("10",10),("15",15),("1000000",1000000),("1000001",1000000),("99999999999999",1000000),("-12",10)]{
        assert_eq!(interval(&s.encode_utf16().collect::<Vec<_>>(),true),Some(v));
    }
    assert_eq!(interval(&[49],false),None);
    assert_eq!(interval(&[54,48,48,48,49],false),Some(60001));
}
#[repr(C)]
#[derive(Clone,Copy)]
struct Input {kind:u32,pad:u32,x:i32,y:i32,data:u32,flags:u32,time:u32,extra:usize}
const N:usize=96;
#[derive(Clone,Copy)]
struct Step { gaps:[u32;N],keys:[u32;N],lock:[bool;N],count:usize,offset:usize }
impl Default for Step{
 fn default()->Self{Self{gaps:[0;N],keys:[0;N],lock:[false;N],count:0,offset:0}}
}
fn clean(mut s:&[u16])->&[u16]{
    while s.first()==Some(&32){s=&s[1..]}
    while s.last()==Some(&32){s=&s[..s.len()-1]}
    s
}
#[cfg(test)]
fn batch(t:&Step,out:&mut [Input;12])->usize{
    for i in 0..t.count{
        let [d,u]=events(t.keys[i]);
        out[i]=d;out[2*t.count-1-i]=u;
    }
    2*t.count
}
type Key=(u32,[u8;6],u16,u16,u16,u8);
const fn cap(k:u32,n:&str,x:u16,y:u16,w:u16,h:u8)->Key{
    let mut b=[0;6];let mut i=0;
    while i<n.len(){b[i]=n.as_bytes()[i];i+=1;}
    (k,b,x,y,w,h)
}
fn caption(b:&[u8;6])->&str{
    let end=b.iter().position(|c|*c==0).unwrap_or(6);
    unsafe{core::str::from_utf8_unchecked(&b[..end])}
}
const KEYS:&[Key]=&[
cap(27,"Esc",20,104,54,36),
cap(112,"F1",78,104,43,36),
cap(113,"F2",125,104,43,36),
cap(114,"F3",172,104,43,36),
cap(115,"F4",219,104,43,36),
cap(116,"F5",266,104,43,36),
cap(117,"F6",313,104,43,36),
cap(118,"F7",360,104,43,36),
cap(119,"F8",407,104,43,36),
cap(120,"F9",454,104,43,36),
cap(121,"F10",501,104,43,36),
cap(122,"F11",548,104,43,36),
cap(123,"F12",595,104,43,36),
cap(192,"~",20,146,38,36),
cap(49,"1",62,146,38,36),
cap(50,"2",104,146,38,36),
cap(51,"3",146,146,38,36),
cap(52,"4",188,146,38,36),
cap(53,"5",230,146,38,36),
cap(54,"6",272,146,38,36),
cap(55,"7",314,146,38,36),
cap(56,"8",356,146,38,36),
cap(57,"9",398,146,38,36),
cap(48,"0",440,146,38,36),
cap(189,"-",482,146,38,36),
cap(187,"=",524,146,38,36),
cap(8,"Back",566,146,72,36),
cap(9,"Tab",20,188,72,36),
cap(81,"Q",96,188,38,36),
cap(87,"W",138,188,38,36),
cap(69,"E",180,188,38,36),
cap(82,"R",222,188,38,36),
cap(84,"T",264,188,38,36),
cap(89,"Y",306,188,38,36),
cap(85,"U",348,188,38,36),
cap(73,"I",390,188,38,36),
cap(79,"O",432,188,38,36),
cap(80,"P",474,188,38,36),
cap(219,"[",516,188,38,36),
cap(221,"]",558,188,38,36),
cap(220,"\\",600,188,38,36),
cap(20,"Caps",20,230,84,36),
cap(65,"A",108,230,38,36),
cap(83,"S",150,230,38,36),
cap(68,"D",192,230,38,36),
cap(70,"F",234,230,38,36),
cap(71,"G",276,230,38,36),
cap(72,"H",318,230,38,36),
cap(74,"J",360,230,38,36),
cap(75,"K",402,230,38,36),
cap(76,"L",444,230,38,36),
cap(186,";",486,230,38,36),
cap(222,"'",528,230,38,36),
cap(13,"Enter",570,230,68,36),
cap(16,"Shift",20,272,106,36),
cap(90,"Z",130,272,38,36),
cap(88,"X",172,272,38,36),
cap(67,"C",214,272,38,36),
cap(86,"V",256,272,38,36),
cap(66,"B",298,272,38,36),
cap(78,"N",340,272,38,36),
cap(77,"M",382,272,38,36),
cap(188,",",424,272,38,36),
cap(190,".",466,272,38,36),
cap(191,"/",508,272,38,36),
cap(46,"Del",550,272,88,36),
cap(17,"Ctrl",20,314,86,36),
cap(18,"Alt",110,314,76,36),
cap(32,"Space",190,314,322,36),
cap(37,"←",516,314,38,36),
cap(40,"↓",558,314,38,36),
cap(39,"→",600,314,38,36),
cap(45,"Ins",648,104,60,36),
cap(36,"Home",648,146,60,36),
cap(33,"PgUp",648,188,60,36),
cap(35,"End",648,230,60,36),
cap(34,"PgDn",648,272,60,36),
cap(38,"↑",648,314,60,36),
cap(1,"ЛКМ",760,115,53,86),
cap(2,"ПКМ",851,115,53,86),
cap(4,"СК",816,127,32,55),
cap(5,"X1",718,194,38,44),
cap(6,"X2",718,242,38,44),
];

fn toggle(step:&mut Step,k:u32)->bool{
    let n=step.count;
    if let Some(i)=step.keys[..n].iter().position(|v|*v==k){
        for j in i+1..n{step.lock[j-1]=step.lock[j];step.keys[j-1]=step.keys[j];step.gaps[j-1]=step.gaps[j]}
        step.count-=1;step.offset=step.offset.min(step.count.saturating_sub(6));step.gaps[0]=0;
    }else{
        if n==N{return false}
        let mut i=n;
        if matches!(k,16..=18){
            while i>0 && !matches!(step.keys[i-1],16..=18){step.lock[i]=step.lock[i-1];step.keys[i]=step.keys[i-1];step.gaps[i]=step.gaps[i-1];i-=1}
        }
        step.lock[i]=false;step.keys[i]=k;step.gaps[i]=0;
        step.count+=1;step.offset=i.saturating_sub(5);
    }
    true
}
#[test]
fn selection(){
    let mut t=Step::default();
    for k in [27,17,16,1,1]{assert!(toggle(&mut t,k))}
    assert_eq!(&t.keys[..t.count],&[17,16,27]);
    for k in [17,16,27]{toggle(&mut t,k);}
    assert_eq!(t.count,0);
    for (i,key) in KEYS.iter().enumerate(){assert!(!caption(&key.1).is_empty());assert!(!KEYS[..i].iter().any(|a|a.0==key.0));}
}
fn allowed(k:u32,other:u32,t:&Step)->bool{
    k>6 && !matches!(k,16..=18|123) && k!=other && !t.keys[..t.count].contains(&k) && KEYS.iter().any(|v|v.0==k)
}
#[test]
fn assignments(){
    let mut t=Step::default();
    assert!(allowed(117,40,&t));assert!(allowed(118,117,&t));
    toggle(&mut t,81);
    for k in [1,17,40,81,123,0]{assert!(!allowed(k,40,&t))}
    assert!(allowed(38,40,&t));
}
#[test]
fn chord(){
    let mut t=Step::default();
    for k in [27,17,16]{toggle(&mut t,k);}
    let mut b=[events(1)[0];12];
    assert_eq!(batch(&t,&mut b),6);
    for (i,k) in [17,16,27,27,16,17].iter().enumerate(){
        assert_eq!((b[i].x,b[i].y),(*k,if i<3{0}else{2}));
    }
    assert_eq!(number(clean(&[32,49,48,48,32])),Some(100));
}
#[repr(C)]
struct Draw{kind:u32,id:u32,item_id:u32,action:u32,state:u32,hwnd:usize,dc:usize,r:[i32;4],data:usize}

#[test]
fn drawitem_win64_layout(){
    use core::mem::{offset_of,size_of};
    assert_eq!(size_of::<Draw>(),64);
    assert_eq!(offset_of!(Draw,hwnd),24);
    assert_eq!(offset_of!(Draw,dc),32);
    assert_eq!(offset_of!(Draw,r),40);
    assert_eq!(offset_of!(Draw,data),56);
}
fn boundary(t:&Step,first:usize)->usize{
    let mut end=first+1;
    while end<t.count && t.gaps[end]==0{end+=1}
    end
}
#[test]
fn delays(){
    let mut t=Step::default();
    for k in [17,16,82]{toggle(&mut t,k);}
    assert_eq!(boundary(&t,0),3);
    t.gaps[1]=100;t.gaps[2]=1;
    assert_eq!([boundary(&t,0),boundary(&t,1),boundary(&t,2)],[1,2,3]);
    toggle(&mut t,16);assert_eq!((t.keys[1],t.gaps[1]),(82,1));
    toggle(&mut t,17);assert_eq!(t.gaps[0],0);
}
#[test]
fn z_key(){
    let k=KEYS.iter().find(|k|caption(&k.1)=="Z").unwrap().0;
    let mut t=Step::default();
    assert!(toggle(&mut t,k));
    assert_eq!(&t.keys[..t.count], &[90]);
    let [down,up]=events(k);
    assert_eq!((down.x,down.y,up.x,up.y),(90,0,90,2));
    assert!(toggle(&mut t,k));
    assert_eq!(t.count,0);
}
type Config=[u32;5+2*N];
fn pack(t:&Step,keys:[u32;2],ms:u32,repeat:bool,c:&mut Config){
 c[0]=0x56434c32;c[1]=keys[0]|(keys[1]<<8);c[2]=ms;c[3]=repeat as u32;c[4]=t.count as u32;
 for i in 0..t.count{c[5+2*i]=t.keys[i]|((t.lock[i] as u32)<<8);c[6+2*i]=t.gaps[i];}
}
fn unpack(c:&Config,t:&mut Step)->Option<[u32;2]>{
 if c[0]!=0x56434c32||c[4]>N as u32||!(10..=1000000).contains(&c[2])||c[3]>1{return None}
 let keys=[c[1]&255,c[1]>>8];t.count=c[4] as usize;t.offset=0;
 for i in 0..t.count{
    let code=c[5+2*i];let k=code&255;let gap=c[6+2*i];
    if code>511||gap>1000000||!KEYS.iter().any(|a|a.0==k)||t.keys[..i].contains(&k){return None}
    t.keys[i]=k;t.gaps[i]=gap;t.lock[i]=code>255;
 }
 if allowed(keys[0],keys[1],t)&&allowed(keys[1],keys[0],t){Some(keys)}else{None}
}
#[test]
fn profiles(){
 let mut t=Step::default();
 for k in 65..=90{toggle(&mut t,k);}
 t.lock[10]=true;t.gaps[12]=1000000;
 assert_eq!(t.offset,20);
 let mut c=[0;5+2*N];pack(&t,[38,40],1000000,true,&mut c);
 let mut r=Step::default();assert_eq!(unpack(&c,&mut r),Some([38,40]));
 assert!(r.lock[10]);assert_eq!(r.gaps[12],1000000);toggle(&mut r,65);assert!(r.lock[9]);
 c[4]=999;assert!(unpack(&c,&mut r).is_none());
}
fn can_repeat(k:u32)->bool{!matches!(k,1..=6|16..=20|91|92|144|145|160..=165)}
#[test]
fn pulse_keys(){
 for k in [49,48,90,116]{assert!(can_repeat(k))}
 for k in [1,2,4,5,6,16,17,18,20,91]{assert!(!can_repeat(k))}
}
#[cfg(windows)]
mod app {
use super::*;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo)->!{unsafe{ExitProcess(1)}}

#[link(name="kernel32",kind="raw-dylib")]
extern "system"{
    fn GetTickCount64()->u64;
    fn CreateWaitableTimerExW(sa:usize,name:usize,flags:u32,access:u32)->usize;
    fn SetWaitableTimer(h:usize,due:*const i64,period:i32,cb:usize,arg:usize,resume:i32)->i32;
    fn ExitProcess(code:u32)->!;
    fn GetModuleHandleW(name:usize)->usize;
}
#[repr(C)]
struct Message {window:usize,id:u32,param:usize,lparam:isize,time:u32,x:i32,y:i32,private:u32}
#[link(name="user32",kind="raw-dylib")]
extern "system"{
    fn RegisterHotKey(hwnd:usize,id:i32,mods:u32,vk:u32)->i32;
    fn UnregisterHotKey(hwnd:usize,id:i32)->i32;
    fn GetMessagePos()->u32;
    fn ScreenToClient(h:usize,p:*mut [i32;2])->i32;
    fn GetAsyncKeyState(key:i32)->i16;
    fn MsgWaitForMultipleObjectsEx(n:u32,p:*const usize,ms:u32,mask:u32,flags:u32)->u32;
    fn PeekMessageW(msg:*mut Message,h:usize,min:u32,max:u32,opt:u32)->i32;
    fn GetClientRect(h:usize,r:*mut [i32;4])->i32;
    fn GetDC(h:usize)->usize;
    fn ReleaseDC(h:usize,dc:usize)->i32;
    fn SetFocus(h:usize)->usize;
    fn MessageBoxW(h:usize,msg:*const u16,title:*const u16,flags:u32)->i32;
    fn EnableWindow(h:usize,b:i32)->i32;
    fn SetCapture(h:usize)->usize;
    fn ReleaseCapture()->i32;
    fn GetMessageW(msg:*mut Message,hwnd:usize,min:u32,max:u32)->i32;
    fn SetTimer(hwnd:usize,id:usize,ms:u32,callback:usize)->usize;
    fn KillTimer(hwnd:usize,id:usize)->i32;
    fn SendInput(n:u32,inputs:*const Input,size:i32)->u32;
    fn GetSystemMetrics(i:i32)->i32;
    fn GetWindow(h:usize,c:u32)->usize;
    fn GetDlgItem(h:usize,id:i32)->usize;
    fn SetWindowLongPtrW(h:usize,id:i32,v:isize)->isize;
    fn GetWindowLongPtrW(h:usize,id:i32)->isize;
    fn InvalidateRect(h:usize,r:usize,e:i32)->i32;
    fn DrawTextW(dc:usize,t:*const u16,n:i32,r:*mut [i32;4],flags:u32)->i32;
    fn RegisterClassW(c:*const Class)->u16;
    fn CreateWindowExW(ex:u32,c:*const u16,t:*const u16,s:u32,x:i32,y:i32,w:i32,h:i32,parent:usize,id:usize,inst:usize,p:usize)->usize;
    fn LoadImageW(inst:usize,id:usize,kind:u32,w:i32,h:i32,flags:u32)->usize;
    fn LoadIconW(inst:usize,id:usize)->usize;
    fn DrawIconEx(dc:usize,x:i32,y:i32,icon:usize,w:i32,h:i32,frame:u32,brush:usize,flags:u32)->i32;
    fn LoadCursorW(inst:usize,id:usize)->usize;
    fn DefWindowProcW(h:usize,m:u32,w:usize,l:isize)->isize;
    fn PostMessageW(h:usize,m:u32,w:usize,l:isize)->i32;
    fn PostQuitMessage(n:i32);
    fn SendMessageW(h:usize,m:u32,w:usize,l:isize)->isize;
    fn SetWindowTextW(h:usize,t:*const u16)->i32;
    fn GetWindowTextW(h:usize,t:*mut u16,n:i32)->i32;
    fn ShowWindow(h:usize,n:i32)->i32;
    fn GetForegroundWindow()->usize;
    fn TranslateMessage(m:*const Message)->i32;
    fn DispatchMessageW(m:*const Message)->isize;

}
#[link(name="gdi32",kind="raw-dylib")]
extern "system"{
    fn SelectObject(dc:usize,o:usize)->usize;
    fn GetStockObject(i:i32)->usize;
    fn SetDCBrushColor(dc:usize,color:u32)->u32;
    fn SetTextColor(dc:usize,color:u32)->u32;
    fn SetBkColor(dc:usize,c:u32)->u32;
    fn CreateSolidBrush(c:u32)->usize;
    fn GetTextExtentPoint32W(dc:usize,str:*const u16,n:i32,size:*mut [i32;2])->i32;
    fn SetDCPenColor(dc:usize,c:u32)->u32;
    fn Ellipse(dc:usize,x:i32,y:i32,r:i32,b:i32)->i32;
    fn Polygon(dc:usize,pts:*const [i32;2],n:i32)->i32;
    fn SetViewportOrgEx(dc:usize,x:i32,y:i32,p:usize)->i32;
    fn SetBkMode(dc:usize,m:i32)->i32;
    fn RoundRect(dc:usize,x:i32,y:i32,r:i32,b:i32,w:i32,h:i32)->i32;
    fn CreateFontW(height:i32,w:i32,e:i32,o:i32,weight:i32,i:u32,u:u32,s:u32,c:u32,out:u32,clip:u32,q:u32,p:u32,name:*const u16)->usize;
}
#[repr(C)]
struct Class{style:u32,proc:unsafe extern "system" fn(usize,u32,usize,isize)->isize,extra:i32,win:i32,instance:usize,icon:usize,cursor:usize,bg:usize,menu:usize,name:*const u16}
const BG:u32=0x1d191b;

const LILAC:u32=0xead8df;
const PANEL:u32=0x322c30;
const VIOLET:u32=0xf667ad;
#[repr(C)]
struct Vertex{x:i32,y:i32,r:u16,g:u16,b:u16,a:u16}
#[link(name="msimg32",kind="raw-dylib")]
extern "system"{
    fn GradientFill(dc:usize,v:*const Vertex,count:u32,rect:*const u32,n:u32,mode:u32)->i32;
}
unsafe fn gradient(dc:usize,w:i32,h:i32,a:u32,b:u32,horiz:bool){
    let vertex=|x,y,c:u32|Vertex{x,y,r:(c as u16)<<8,g:(c&0xff00) as u16,b:((c>>8)&0xff00) as u16,a:0};
    GradientFill(dc,[vertex(0,0,a),vertex(w,h,b)].as_ptr(),2,[0,1].as_ptr(),1,(!horiz) as u32);
}
unsafe fn orbits(dc:usize,x:i32,y:i32,r:i32,color:u32){
    let p=SelectObject(dc,GetStockObject(19));
    let b=SelectObject(dc,GetStockObject(5));
    SetDCPenColor(dc,color);
    for a in 1..=6{
        let d=a*r;
        Ellipse(dc,x-d,y-d,x+d,y+d);
    }
    SelectObject(dc,b);SelectObject(dc,p);
}
unsafe fn draw(d:&mut Draw,k:u32,label:&str,active:bool){
    let dc=d.dc;

    let brush=SelectObject(dc,GetStockObject(18));
    let pen=SelectObject(dc,GetStockObject(8));
    let font=SelectObject(dc,SendMessageW(d.hwnd,49,0,0) as usize);
    let [_,_,w,h]=d.r;
    let body=k==255;
    let primary=matches!(d.id,11|19|23);
    let header=d.id==91;
    let slot=if (82..=86).contains(&d.id){GetWindowLongPtrW(d.hwnd,-21)}else{-1};
    let accent=d.id==71||d.id==18||(30..35).contains(&d.id);
    let pressed=k==0 && d.state&1!=0;
    let ink=0x130c12;
    let paint=|color,x,y,r,b,rad|{
        SetDCBrushColor(dc,color);
        RoundRect(dc,x,y,r,b,rad,rad);
    };
    let fill=if pressed{0xc579a9}else{PANEL};
    if d.id==70{
        paint(BG,0,0,w,h,0);
        paint(0x482743,24,6,412,13,7);
        let x=24+PIX;let r=x+388-travel();
        paint(if DRAG>=0{0xffb5e3}else{0xef74ac},x,3,r,16,13);
        for i in -1..=1{let m=(r+x)/2+i*4;paint(0xffddfa,m,6,m+2,13,2);}
        for (c,v) in [(10,-1),(425,1)]{
            paint(0x482743,c-10,0,c+11,19,8);
            SetDCBrushColor(dc,if DIR==v{0xffffff}else{0xff9fce});
            Polygon(dc,[[c-3*v,4],[c,4],[c+5*v,9],[c,14],[c-3*v,14],[c+2*v,9]].as_ptr(),6);
        }
        SelectObject(dc,font);SelectObject(dc,brush);SelectObject(dc,pen);return
    }
    if header{
        let (a,b)=if w<400{(0xffa4ef,0xe96fad)}else if w>600{(0xff9ac1,0xf16cca)}else{(0xfea7d6,0xe55094)};
        gradient(dc,w,h,a,b,true);
        let cx=w-if w<350{25}else{58};
        if w>350{orbits(dc,cx,h/2,11,0xac3879);}
        DrawIconEx(dc,14,h/2-20,GetWindowLongPtrW(d.hwnd,-21) as usize,40,40,0,0,3);
        let cy=h/2;
        SetDCBrushColor(dc,ink);
        Polygon(dc,[[cx,cy-16],[cx+4,cy-4],[cx+16,cy],[cx+4,cy+4],[cx,cy+16],[cx-4,cy+4],[cx-16,cy],[cx-4,cy-4]].as_ptr(),8);
        d.r[0]=63;
    }else if body{
        paint(ink,0,0,w,h,98);
        paint(0x39263a,1,1,w-2,h-3,98);
        orbits(dc,w/2,h/2,10,0x985e9b);
        paint(0xf885cc,w/2-5,h/2-5,w/2+5,h/2+5,10);
    }else{
        let depth=if pressed{1}else{3};
        paint(0x090709,0,0,w,h,3);
        if d.id==25{paint(PANEL,1,1,w-depth,h-depth,2);}
        else{
            let (a,b)=if pressed{(0xffc5ec,0xef88cb)}
                else if active{(0xb9ffd2,0x83dd57)}
                else if primary{(0xff91bd,0xec80ed)}
                else if slot==1{(0x5542d7,0x4024a8)}
                else if slot==2{(0x493351,0x332333)}
                else if accent{(0xf692ce,0xee68a5)}
                else if d.id==12{(0x493240,0x30222e)}
                else{(0x3e373c,0x292529)};
            gradient(dc,w-depth,h-depth,a,b,slot==1||primary||accent);
            paint(if slot==1{0x9683ff}else if slot==2{0x836aa5}else if primary||accent||active{0xffcdf6}else{0x5b4b55},0,0,w-depth,2,0);
        }
        d.r[2]-=depth;d.r[3]-=depth;
    }
    if (60..66).contains(&d.id){
        let checked=GetWindowLongPtrW(d.hwnd,-21)!=0;
        paint(if checked{0x9cf576}else{0xd499c6},0,0,19,19,3);
        if checked{
            SetDCBrushColor(dc,ink);
            Polygon(dc,[[3,9],[5,7],[8,10],[14,4],[16,6],[8,15]].as_ptr(),6);
        }else{paint(PANEL,2,2,17,17,2);}
    }
    if matches!(d.id,20|21){
        let x=w-22;
        SetDCBrushColor(dc,0xffcafa);
        Polygon(dc,[[x,16],[x+1,12],[x+9,4],[x+13,8],[x+5,16],[x,17]].as_ptr(),6);
        SetDCBrushColor(dc,fill);
        Polygon(dc,[[x+6,6],[x+7,5],[x+13,11],[x+12,12]].as_ptr(),4);
        Polygon(dc,[[x+1,15],[x+2,13],[x+4,15]].as_ptr(),3);
    }
    if d.id==11{SetDCBrushColor(dc,ink);Polygon(dc,[[52,12],[52,26],[63,19]].as_ptr(),3);}
    if d.id==13{
        let active=GetWindowLongPtrW(d.hwnd,-21)!=0;paint(if active{VIOLET}else{0x81696f},w-55,7,w-10,h-7,22);
        let x=if active{w-31}else{w-52};
        paint(0xffffff,x,10,x+17,h-10,18);
        d.r[0]=14;
    }
    SetTextColor(dc,if primary||accent||header||pressed{ink}else if slot==0{0xaba2ac}else if d.id==12||(1101..=1105).contains(&d.id){0xd6b9ff}else if active && d.id!=13{0x273516}else{0xfff6fa});
    SetBkMode(dc,1);
    let mut buf=[0;32];
    let n=if k==0{GetWindowTextW(d.hwnd,buf.as_mut_ptr(),32)}else{
        let mut len=0;for c in label.encode_utf16(){buf[len]=c;len+=1}len as i32
    };
    DrawTextW(dc,buf.as_ptr(),n,&mut d.r,if d.id==13||header{0x824}else{0x825});
    SelectObject(dc,font);SelectObject(dc,pen);SelectObject(dc,brush);
}
unsafe fn panel(h:usize,id:usize,dc:usize,point:[i32;2]){
    let bits=GetWindowLongPtrW(h,-21) as *const u8;
    let tile=|k,n,x,y,w,height|{
        if dc==0{
            if (x..x+w).contains(&point[0]) && (y..y+height).contains(&point[1]){
                PostMessageW(h,0x8001,100+k as usize,0);
            }
        }else{
            SetViewportOrgEx(dc,x,y,0);
            let mut item=Draw{kind:4,id:id as u32,item_id:0,action:1,state:0,hwnd:h,dc,r:[0,0,w,height],data:0};
            draw(&mut item,k,n,!bits.is_null() && k<255 && *bits.add(k as usize)!=0);
        }
    };
    for &(k,ref n,x,y,w,ht) in KEYS{
        if (k<7)==(id==81){
            let (a,b)=if k<7{(x-702,y-109)}else{(x,y-96)};
            tile(k,caption(n),a as i32,b as i32,w as i32,ht as i32);
        }
    }
    if dc!=0 && id==81{tile(255,"",58,96,144,145)}
    if dc!=0{SetViewportOrgEx(dc,0,0,0);}
}
fn name(k:u32)->&'static str{KEYS.iter().find(|x|x.0==k).map(|x|caption(&x.1)).unwrap_or("?")}
unsafe fn decimal(h:usize,mut n:u32){
    let mut b=[0u16;12];let mut i=11;
    loop{i-=1;b[i]=48+(n%10) as u16;n/=10;if n==0{break}}
    SetWindowTextW(h,b[i..].as_ptr());
}
unsafe fn normalize_pause(field:usize,commit:bool)->u32{
    let mut buf=[0;16];
    let len=GetWindowTextW(field,buf.as_mut_ptr(),16) as usize;
    let input=&buf[..len];
    let Some(v)=interval(input,commit) else{return 10};
    if number(input)!=Some(v)||input.first()==Some(&48){
        decimal(field,v);
        SendMessageW(field,177,0x7fffffff,-1);
    }
    v
}
unsafe fn refresh(h:usize,kb:usize,mouse:usize,t:&Step,mode:usize,keys:[u32;2]){
    // Owned by the GUI thread, paint callbacks read only during dispatch.
    static mut PICKED:[u8;256]=[0;256];
    let picked=core::ptr::addr_of_mut!(PICKED).cast::<u8>();
    for k in 0..256{*picked.add(k)=0;}
    if mode==0{for i in 0..t.count{*picked.add(t.keys[i] as usize)=1;}}else{*picked.add(keys[mode-1] as usize)=1}
    for (win,id) in [(kb,80),(mouse,81)]{
        let p=GetDlgItem(win,id);SetWindowLongPtrW(p,-21,picked as isize);InvalidateRect(p,0,0);
    }
    let scroll=GetDlgItem(h,70);
    let max=t.count.saturating_sub(6) as i32;
    if MAX!=max{MAX=max;DRAG=-1;POS=t.offset as i32;PIX=target();}
    POS=t.offset as i32;
    InvalidateRect(scroll,0,0);
    ShowWindow(scroll,if t.count>6{5}else{0});
    ShowWindow(GetDlgItem(h,93),if t.count>1{5}else{0});
    ShowWindow(GetDlgItem(h,99),if t.count==0{5}else{0});
    for i in 0..6{
        let j=t.offset+i;
        let key=GetDlgItem(h,40+i as i32);
        let check=GetDlgItem(h,60+i as i32);
        if j<t.count{
            text(key,name(t.keys[j]));
            SetWindowLongPtrW(check,-21,t.lock[j] as isize);
            InvalidateRect(check,0,0);
        }
        for child in [key,check]{ShowWindow(child,if j<t.count{5}else{0});}
        if i>0{
            let plus=GetDlgItem(h,29+i as i32);
            let unit=GetDlgItem(h,49+i as i32);
            if j<t.count{decimal(unit,t.gaps[j]);}
            for child in [plus,unit]{ShowWindow(child,if j<t.count{5}else{0});}
        }
    }
    for i in 0..2{text(GetDlgItem(h,20+i as i32),if mode==i+1{"Нажмите…"}else{name(keys[i])});}
}
unsafe fn bind(h:usize,keys:&mut [u32;2],t:&Step,i:usize,k:u32)->&'static str{
    let id=i as i32+1;
    let err=if !allowed(k,keys[1-i],t){"Выберите отдельную клавишу, например F6 или F7."}
    else if RegisterHotKey(h,id,0x4000,k)!=0{
        keys[i]=k;
        return "Клавиша назначена. Изменение уже действует.";
    }else{"Клавиша занята. Возвращено прежнее назначение."};
    if RegisterHotKey(h,id,0x4000,keys[i])==0{keys[i]=0;return "Клавиша занята. Назначьте другую."}
    err
}
static mut MAX:i32=0;
static mut POS:i32=0;
static mut PIX:i32=0;
static mut DRAG:i32=-1;
static mut DIR:i32=0;
static mut WHEEL:i32=0;
const ANIM:usize=0x70000001;
const HOLD:usize=ANIM+1;
unsafe fn travel()->i32{388-(388*6/(MAX+6)).max(38)}
unsafe fn target()->i32{(POS*travel()+MAX/2)/MAX.max(1)}
unsafe fn slide(h:usize,n:i32){
    let next=n.clamp(0,MAX);
    if next!=POS{POS=next;PostMessageW(h,0x8001,500+POS as usize,0);}
    if DRAG<0&&PIX!=target(){SetTimer(h,ANIM,16,0);}
    InvalidateRect(GetDlgItem(h,70),0,0);
}
unsafe fn drag(h:usize,x:i32){
    let span=travel().max(1);
    PIX=(x-24-DRAG).clamp(0,span);
    slide(h,(PIX*MAX+span/2)/span);
}
unsafe extern "system" fn proc(h:usize,m:u32,w:usize,l:isize)->isize{
    match m{
        16 if GetWindow(h,4)!=0=>{ShowWindow(h,0);PostMessageW(GetWindow(h,4),0x8001,if GetDlgItem(h,82)!=0{87}else if GetDlgItem(h,23)!=0{24}else{19},0);}
        2=>{if GetWindow(h,4)==0{PostQuitMessage(0)}}

        0x138|0x133|0x135=>{
            let edit=m==0x133;
            let col=if edit{PANEL}else{BG};
            SetBkColor(w,col);SetDCBrushColor(w,col);
            SetTextColor(w,if edit||l as usize==GetDlgItem(h,92){0xfff6fa}else{LILAC});
            return GetStockObject(18) as isize
        }
        43=>{
            let d=&mut *(l as *mut Draw);
            if matches!(w,80|81){panel(d.hwnd,w,d.dc,[0;2]);}else{draw(d,0,"",false)}
            return 1
        },
        273 if w&65535==2 && matches!(w>>16,0x300|0x200)=>{
            normalize_pause(l as usize,w>>16==0x200);
            if w>>16==0x200{PostMessageW(h,0x8001,88,0);}
        }
        273 if matches!(w&65535,80|81) && matches!(w>>16,0|5)=>{
            let xy=GetMessagePos();
            let mut p=[xy as i16 as i32,(xy>>16) as i16 as i32];
            ScreenToClient(l as usize,&mut p);
            panel(l as usize,w&65535,0,p);
        }
        513 if MAX>0&&GetDlgItem(h,70)!=0&&(192..211).contains(&(l>>16))&&(18..454).contains(&(l as i16))=>{
            let x=l as i16 as i32-18;
            SetCapture(h);
            if x<24||x>=412{
                DIR=if x<24{-1}else{1};slide(h,POS+DIR);SetTimer(h,HOLD,330,0);
            }else{
                KillTimer(h,ANIM);
                let width=388-travel();
                DRAG=if x>=24+PIX&&x<24+PIX+width{x-24-PIX}else{width/2};
                drag(h,x);
            }
        }
        512 if DRAG>=0=>drag(h,l as i16 as i32-18),
        514|533 if DIR!=0||DRAG>=0=>{
            KillTimer(h,HOLD);DIR=0;DRAG=-1;slide(h,POS);
            if m==514{ReleaseCapture();}
        }
        522|526 if MAX>0&&GetDlgItem(h,70)!=0&&DRAG<0=>{
            WHEEL+=(w>>16) as i16 as i32*if m==522{-1}else{1};
            let steps=WHEEL/120;WHEEL%=120;slide(h,POS+steps);
        }
        275 if w==HOLD&&DIR!=0=>{slide(h,POS+DIR);SetTimer(h,HOLD,85,0);}
        275 if w==ANIM=>{
            let d=target()-PIX;
            if DRAG>=0||d==0{KillTimer(h,ANIM);}else{
                PIX+=d.signum()*((d.abs()+2)/3);
                InvalidateRect(GetDlgItem(h,70),0,0);
            }
        }
        513 if (l>>16)<60=>{ReleaseCapture();SendMessageW(h,161,2,0);}
        273 if (82..=86).contains(&w)||(1101..=1105).contains(&w)=>{PostMessageW(GetWindow(h,4),0x8001,w,0);}
        273 if w==71=>{PostMessageW(h,0x8001,w,0);}
        273 if w==76=>{ShowWindow(h,6);}
        273 if w==77=>{PostMessageW(h,16,0,0);}
        273 if (60..66).contains(&w)=>{PostMessageW(h,0x8001,w,0);}
        273 if w==25=>{SetFocus(GetDlgItem(h,2));}
        273 if (10..=24).contains(&w)||(30..35).contains(&w)=>{PostMessageW(h,0x8001,w,0);}
        _=>return DefWindowProcW(h,m,w,l)
    }
    0
}
fn wide(s:&str)->[u16;160]{
    let mut b=[0;160];
    for (i,c) in s.encode_utf16().enumerate(){b[i]=c}
    b
}
unsafe fn text(h:usize,s:&str){SetWindowTextW(h,wide(s).as_ptr());}
unsafe fn read(h:usize,b:&mut [u16])->&[u16]{
    let n=GetWindowTextW(h,b.as_mut_ptr(),b.len() as i32);
    clean(&b[..n as usize])
}
#[link(name="advapi32",kind="raw-dylib")]
extern "system"{
 fn RegDeleteKeyValueW(h:isize,path:*const u16,name:*const u16)->i32;
 fn RegSetKeyValueW(h:isize,path:*const u16,name:*const u16,ty:u32,data:*const u32,len:u32)->i32;
 fn RegGetValueW(h:isize,path:*const u16,name:*const u16,flags:u32,ty:usize,data:*mut u32,len:*mut u32)->i32;
}
#[inline(never)]
unsafe fn profile(save:bool,slot:u16,h:usize,t:&mut Step,keys:&mut [u32;2],delay:usize,repeat:usize)->&'static str{
 let mut c=[0;5+2*N];let mut len=core::mem::size_of::<Config>() as u32;
 let path=wide(r"Software\ClickViolet\Slots18");let name=[48+slot,0];let hk=-2147483647isize;
 if save{
    if keys.contains(&0){return "Сначала назначьте запуск и стоп."}
    pack(t,*keys,normalize_pause(delay,true),GetWindowLongPtrW(repeat,-21)!=0,&mut c);
    return if RegSetKeyValueW(hk,path.as_ptr(),name.as_ptr(),3,c.as_ptr(),len)==0{SAVED}else{"Не удалось сохранить конфиг."}
 }
 if RegGetValueW(hk,path.as_ptr(),name.as_ptr(),8,0,c.as_mut_ptr(),&mut len)!=0||len!=core::mem::size_of::<Config>() as u32{return "Конфиг пуст или недоступен."}
 let mut next=Step::default();
 let Some(new)=unpack(&c,&mut next) else{return "Некорректный конфиг."};
 for id in 1..=2{UnregisterHotKey(h,id);}
 if RegisterHotKey(h,1,0x4000,new[0])==0||RegisterHotKey(h,2,0x4000,new[1])==0{
    UnregisterHotKey(h,1);
    for i in 0..2{if keys[i]!=0&&RegisterHotKey(h,i as i32+1,0x4000,keys[i])==0{keys[i]=0;}}
    return "Горячие клавиши конфига заняты."
 }
 *keys=new;*t=next;decimal(delay,c[2]);SetWindowLongPtrW(repeat,-21,c[3] as isize);InvalidateRect(repeat,0,1);
 LOADED
}

static SAVED:&str="Конфиг сохранён.";static LOADED:&str="Конфиг загружен."; 
unsafe fn used(n:u16)->bool{
 let mut size=0;
 RegGetValueW(-2147483647,wide(r"Software\ClickViolet\Slots18").as_ptr(),[48+n,0].as_ptr(),8,0,core::ptr::null_mut(),&mut size)==0
}
struct Run{due:[u64;N],pos:usize,down:[bool;N]}
impl Run{
 fn active(&self)->bool{self.pos!=0||self.down.contains(&true)}
 unsafe fn pulse(&mut self,t:&Step,ms:u32)->Option<u32>{
    let now=GetTickCount64();
    let mut wait=20;
    for i in 0..t.count{
        if !self.down[i]||self.due[i]==0{continue}
        if now>=self.due[i]{
            if SendInput(1,&events(t.keys[i])[0],40)!=1{return None}
            self.due[i]=now+ms as u64;
        }
        wait=wait.min(self.due[i]-now);
    }
    Some(wait as u32)
 }
 unsafe fn release(&mut self,t:&Step,all:bool)->bool{
    let mut ok=true;
    for i in (0..t.count).rev(){
        if self.down[i]&&(all||!t.lock[i]){
            if SendInput(1,&events(t.keys[i])[1],40)==1{self.down[i]=false}else{ok=false}
        }
    }
    self.pos=0;ok
 }
 unsafe fn advance(&mut self,t:&Step,clock:usize)->bool{
    let start=self.pos;
    if !self.release(t,true){return false}
    self.pos=start;
    let end=boundary(t,self.pos);
    while self.pos<end{
        let i=self.pos;
        if !self.down[i]{
            if SendInput(1,&events(t.keys[i])[0],40)!=1{return false}
            self.down[i]=true;
            self.due[i]=if t.lock[i]&&can_repeat(t.keys[i]){GetTickCount64()+350}else{0};
        }
        self.pos+=1;
    }
    if !self.release(t,false){return false}
    if end==t.count{return true}
    self.pos=end;
    SetWaitableTimer(clock,&(-10000i64*t.gaps[end] as i64),0,0,0,0)!=0
 }
}
#[no_mangle]
pub unsafe extern "system" fn start()->!{
    let inst=GetModuleHandleW(0);
    let cname=wide("ClickWindow");
    let class=Class{style:0,proc,extra:0,win:0,instance:inst,icon:LoadIconW(inst,1),cursor:LoadCursorW(0,32512),bg:CreateSolidBrush(BG),menu:0,name:cname.as_ptr()};
    if RegisterClassW(&class)==0{ExitProcess(1)}
    let sw=GetSystemMetrics(0);
    let sh=GetSystemMetrics(1);
    let window=|title:&str,owner,x,y,w,height|{
        let v=CreateWindowExW(0,cname.as_ptr(),wide(title).as_ptr(),if owner==0{0x800a0000}else{0x80000000},x,y,w,height,owner,0,inst,0);
        if v==0{ExitProcess(1)}v
    };
    let x=((sw-990)/2).max(0);
    let y=((sh-402)/2).max(0);
    let h=window("Click   /   Violet + 1.8.2",0,(sw-472)/2,(sh-488)/2,472,488);
    let cfg=window("Конфиги",h,(sw-436)/2,(sh-250)/2,436,250);
    let kb=window("Выбор кнопок",h,x,y,960,402);
    let mouse=kb;
    let editor=window("Задержка",h,(sw-330)/2,(sh-224)/2,314,224);
    let font=|sz,weight|CreateFontW(sz,0,0,0,weight,0,0,0,1,0,0,5,0,wide("Segoe UI").as_ptr());
    let regular=font(-15,600);
    let title=font(-19,600);
    let brand=font(-23,600);
    let bold=regular;
    let add=|parent,c:&str,s:&str,id,style:u32,x,y,w,height|{
        let style=if c.as_bytes()[0]==66{style|11}else{style};
        let y=if id==91{0}else if id==76||id==77{y}else if parent==h{y+60+if y>=123&&id!=70&&id!=94{52}else{0}}else{y+56};
        let a=CreateWindowExW(0,wide(c).as_ptr(),wide(s).as_ptr(),0x50000000|style,x,y,w,height,parent,id,inst,0);
        if a==0{ExitProcess(2)}
        SendMessageW(a,48,if id==91{brand}else if id==92||(82..=86).contains(&id){title}else if matches!(id,11|12|18..=21|23|24|30..=45){bold}else{regular},1);
        if c.as_bytes()[0]==69{SendMessageW(a,197,if id==1{255}else{14},0);SendMessageW(a,211,3,0x60006);}
        a
    };
    let label=|s:&str,x,y,w|add(h,"STATIC",s,0,0,x,y,w,19);
    let btn=|s:&str,id,x,y,w|add(h,"BUTTON",s,id,0x10000,x,y,w,37);
    let logo=LoadImageW(inst,1,1,40,40,0);
    for (win,caption,width,height) in [(h,"Click Violet +",472,60),(kb,"Выбор кнопок",960,56),(editor,"Задержка",314,56),(cfg,"Конфиги",436,56)]{
        let mut r=[0,0,width,0];
        GetClientRect(win,&mut r);
        let bar=add(win,"BUTTON",caption,91,0x800000b,0,0,r[2]-if win==h{80}else{40},height);
        SetWindowLongPtrW(bar,-21,logo as isize);
        if win==h{add(win,"BUTTON","—",76,11,r[2]-80,0,40,height);}
        add(win,"BUTTON","×",77,11,r[2]-40,0,40,height);
    }
    add(h,"STATIC","Комбинация",92,0,18,16,165,27);
    let cfgbtn=btn("Конфиги",71,188,9,110);
    for i in 0..5{
        add(cfg,"BUTTON","Удалить",1101+i,11,18+i as i32*81,76,76,34);
        add(cfg,"BUTTON","",82+i,11,18+i as i32*81,18,76,51);
    }
    add(cfg,"STATIC","Серый номер создаёт конфиг, белый открывает его. Красным выделен активный конфиг.",0,1,18,127,400,58);
    let mut slot=0u16;
    let mut choosing=false;
    let mut pending=false;
    let mut dirty=false;
    add(h,"STATIC","Выберите кнопки для автоповтора",99,0,18,59,335,35);
    btn("Выбор действий",18,307,9,147);
    for i in 0..6{
        add(h,"BUTTON","",60+i,11,30+i as i32*78,89,21,21);
        add(h,"STATIC","",40+i,1,16+i as i32*78,64,48,22);
        if i>0{
            let px=26+i as i32*78-39;
            add(h,"BUTTON","+",29+i,0x10000,px,57,28,30);
            add(h,"STATIC","",49+i,1,px-20,110,68,19);
        }
    }
    add(h,"STATIC","мс",93,0,18,110,33,19);
    let _scroll=add(h,"BUTTON","",70,0x08000000,18,132,436,19);
    add(h,"STATIC","Галочка — удерживать до следующей группы",94,0,18,99+52,436,21);
    label("Запуск",18,123,105);label("Стоп",167,123,111);add(h,"STATIC","Повтор, мс",0,1,303,123,164,19);
    btn("",20,18,146,138);btn("",21,167,146,138);
    let dc=GetDC(h);
    let prev=SelectObject(dc,regular);
    let mut size=[0,18];
    GetTextExtentPoint32W(dc,wide("0").as_ptr(),1,&mut size);
    SelectObject(dc,prev);
    ReleaseDC(h,dc);
    let line=size[1].clamp(14,31);
    let delay=add(h,"EDIT","100",2,0x4012081,320,146+(37-line)/2,130,line+1);
    add(h,"BUTTON","",25,0x4000000,316,146,138,37);
    let repeat=btn("Повторять",13,18,194,436);
    SetWindowLongPtrW(repeat,-21,1);
    btn("      Старт через 3 с",11,18,246,239);btn("■   Стоп",12,267,246,187);
    let status=add(h,"STATIC","Нажмите «+» между кнопками, чтобы задать задержку. Ноль означает одновременное нажатие.",6,0,18,292,436,74);
    let hint=add(kb,"STATIC","",7,0,20,10,700,25);
    add(kb,"BUTTON","",80,11,0,32,724,258);
    add(kb,"BUTTON","",81,11,726,32,220,258);
    add(kb,"STATIC","СК — нажатие колеса",0,0,746,10,198,21);
    add(kb,"BUTTON","Готово",19,0x10000,750,295,178,32);
    let target=add(editor,"STATIC","",0,1,12,10,288,24);
    let value=add(editor,"EDIT","0",3,0x812081,73,39,168,28);
    let help=add(editor,"STATIC","От 0 до 1 000 000 мс",0,1,10,74,292,23);
    add(editor,"BUTTON","Сохранить",23,0x10000,16,106,138,36);
    add(editor,"BUTTON","Отмена",24,0x10000,164,106,132,36);
    let mut editing=0usize;
    let mut clock=CreateWaitableTimerExW(0,0,2,0x100002);
    if clock==0{clock=CreateWaitableTimerExW(0,0,0,0x100002)}
    let mut run=Run{due:[0;N],pos:0,down:[false;N]};let mut armed=false;
    let mut owner=0usize;
    let mut keys=[38,40];
    let mut t=Step::default();
    let mut mode=0;
    for i in 0..2{
        if RegisterHotKey(h,i as i32+1,0x4000,keys[i])==0{
            keys[i]=0;text(status,"Клавиша занята. Нажмите «?» и выберите другую.");
        }
    }
    refresh(h,kb,mouse,&t,mode,keys);
    ShowWindow(h,5);
    let mut msg:Message=core::mem::zeroed();
    let mut timer=0;
    let mut serial=0;
    let mut waiting=false;
    let mut ms=100;
    let mut looping=true;
    loop{
        if dirty{
            dirty=false;
            if slot!=0 && !pending && t.count!=0 && mode==0{
                let note=profile(true,slot,h,&mut t,&mut keys,delay,repeat);
                if note.as_ptr()!=SAVED.as_ptr(){text(status,note);}
            }
        }
        let cmd=if run.active(){
            let start_down=GetAsyncKeyState(keys[0] as i32)<0;
            if !start_down{armed=true;}
            let n=(run.pos!=0) as u32;
            if GetForegroundWindow()!=owner || GetAsyncKeyState(keys[1] as i32)<0 || (armed&&start_down){12}
            else if let Some(wait)=run.pulse(&t,ms){match MsgWaitForMultipleObjectsEx(n,&clock,wait,0x4ff,4){
                0 if n!=0=>3,
                0|1=>{if PeekMessageW(&mut msg,0,0,0,1)==0{continue} if msg.id==18{break}
                    match (msg.id,msg.param){
                        (0x312,1|2)=>12,(0x8001,v)=>v,
                        (0x113,v) if v==timer&&timer!=0=>2,
                        _=>{TranslateMessage(&msg);DispatchMessageW(&msg);continue}
                    }
                }
                258=>continue,_=>12
            }}else{12}
        }else{
        if GetMessageW(&mut msg,0,0,0)<=0{break}
        match (msg.id,msg.param){
            (0x100,13|9) if msg.window==delay && mode==0=>{
                normalize_pause(delay,true);SetFocus(h);continue
            }
            (0x100,65) if msg.window==delay && GetAsyncKeyState(17)<0=>{
                SendMessageW(delay,177,0,-1);continue
            }
            (0x100,13) if editing!=0=>23,
            (0x100,27) if editing!=0=>24,
            (16,_) if msg.window==h=>{
                if slot!=0&&t.count!=0&&!pending{profile(true,slot,h,&mut t,&mut keys,delay,repeat);}
                break
            }
            (0x8001,v)=>v,
            (0x312,1) if timer==0 && mode==0=>1,
            (0x312,2)=>12,
            (0x113,v) if v==timer && timer!=0=>2,
            (0x100,k) if mode!=0 && msg.lparam&(1<<30)==0=>100+k,
            (0x100,27) if choosing=>87,
            (0x100,27) if GetForegroundWindow()!=h=>19,
            _=>{
                TranslateMessage(&msg);DispatchMessageW(&msg);continue
            }
        }};
        if cmd==88{dirty=true;continue}
        if choosing && (1101..=1105).contains(&cmd){
            let n=(cmd-1100) as u16;
            if !used(n){continue}
            let mut question=wide("Удалить конфиг №0? Восстановить его не получится.");
            question[16]=48+n;
            if MessageBoxW(cfg,question.as_ptr(),wide("Удаление конфига").as_ptr(),0x134)!=6{continue}
            if RegDeleteKeyValueW(-2147483647,wide(r"Software\ClickViolet\Slots18").as_ptr(),[48+n,0].as_ptr())!=0{
                MessageBoxW(cfg,wide("Не удалось удалить конфиг.").as_ptr(),wide("Click Violet +").as_ptr(),16);continue
            }
            if slot==n{
                slot=0;pending=false;dirty=false;
                t=Step::default();decimal(delay,100);SetWindowLongPtrW(repeat,-21,1);InvalidateRect(repeat,0,1);
                text(cfgbtn,"Конфиги");refresh(h,kb,mouse,&t,0,keys);
            }
            text(status,"Конфиг удалён. Номер снова свободен.");
            ShowWindow(GetDlgItem(cfg,cmd as i32),0);
            let b=GetDlgItem(cfg,81+n as i32);
            SetWindowLongPtrW(b,-21,0);InvalidateRect(b,0,1);
            continue
        }
        if choosing && !(82..=87).contains(&cmd){continue}
        dirty=matches!(cmd,88|13|19|23|60..=65)||mode!=0;
        if cmd!=3 && cmd!=2{run.release(&t,true);}
        if timer!=0{KillTimer(h,timer);timer=0;}
        if editing!=0{
            if cmd==23{
                let mut b=[0;16];
                let Some(v)=number(read(value,&mut b)).filter(|n|*n<=1000000) else{text(help,"Введите число от 0 до 1 000 000");continue};
                t.gaps[editing]=v;
                refresh(h,kb,mouse,&t,0,keys);
            }
            ShowWindow(editor,0);editing=0;
            if matches!(cmd,1|23|24){continue}
        }
        if mode!=0{
            let i=mode-1;
            let k=if (100..356).contains(&cmd){(cmd-100) as u32}else{keys[i]};
            let note=bind(h,&mut keys,&t,i,k);
            mode=0;ShowWindow(kb,0);refresh(h,kb,mouse,&t,mode,keys);
            text(status,note);
            if cmd>=100||cmd==19{continue}
        }

        match cmd{
            71=>{
                ShowWindow(kb,0);
                if slot!=0&&t.count!=0{
                    let note=profile(true,slot,h,&mut t,&mut keys,delay,repeat);
                    if note.as_ptr()!=SAVED.as_ptr(){text(status,note);continue}
                }
                for n in 1..=5u16{
                    let b=GetDlgItem(cfg,81+n as i32);
                    ShowWindow(GetDlgItem(cfg,1100+n as i32),if used(n){5}else{0});
                    let label=[48+n,0];
                    SetWindowTextW(b,label.as_ptr());
                    SetWindowLongPtrW(b,-21,if n==slot{1}else if used(n){2}else{0});InvalidateRect(b,0,0);
                }
                choosing=true;ShowWindow(cfg,5);EnableWindow(h,0);continue
            }
            82..=87=>{
                choosing=false;EnableWindow(h,1);ShowWindow(cfg,0);
                if cmd==87{continue}
                let n=(cmd-81) as u16;
                pending=!used(n);
                if pending{
                    t=Step::default();decimal(delay,100);SetWindowLongPtrW(repeat,-21,1);InvalidateRect(repeat,0,1);
                }else{
                    let note=profile(false,n,h,&mut t,&mut keys,delay,repeat);
                    text(status,note);
                    if note.as_ptr()!=LOADED.as_ptr(){continue}
                }
                slot=n;
                text(cfgbtn,["Конфиг 1","Конфиг 2","Конфиг 3","Конфиг 4","Конфиг 5"][slot as usize-1]);
                refresh(h,kb,mouse,&t,0,keys);
                if pending{
                    text(hint,"Выберите кнопки нового конфига и нажмите «Готово».");
                    text(GetDlgItem(kb,19),"Готово");ShowWindow(kb,5);
                }
                continue
            }
            500..=596=>{
                t.offset=(POS as usize).min(t.count.saturating_sub(6));
                refresh(h,kb,mouse,&t,0,keys);continue
            }
            60..=65=>{
                let i=t.offset+cmd-60;
                if i<t.count{
                    if !t.lock[..t.count].contains(&true){
                        SetWindowLongPtrW(repeat,-21,0);InvalidateRect(repeat,0,1);
                    }
                    t.lock[i]=!t.lock[i];
                    text(status,if t.lock[i]{"Удержание действует до конца паузы. В последней группе — до остановки или начала нового цикла."}else{"Удержание этой кнопки выключено."});
                }
                refresh(h,kb,mouse,&t,0,keys);continue
            }
            30..=34=>{
                let i=t.offset+cmd-29;
                if i>=t.count{continue}
                editing=i;
                let mut b=[0u16;64];
                for (j,c) in name(t.keys[i-1]).encode_utf16().chain("  →  ".encode_utf16()).chain(name(t.keys[i]).encode_utf16()).enumerate(){b[j]=c;}
                SetWindowTextW(target,b.as_ptr());
                decimal(value,t.gaps[i]);text(help,"От 0 до 1 000 000 мс");
                ShowWindow(editor,5);SetFocus(value);SendMessageW(value,177,0,-1);continue
            }
            13=>{
                SetWindowLongPtrW(repeat,-21,(GetWindowLongPtrW(repeat,-21)==0) as isize);
                InvalidateRect(repeat,0,1);continue
            }
            20|21=>{
                mode=cmd-19;
                UnregisterHotKey(h,mode as i32);
                
                let note=if mode==1{"Запуск — нажмите физическую клавишу или выберите её мышью."}else{"Стоп — нажмите физическую клавишу или выберите её мышью."};
                text(hint,note);text(status,note);
                text(GetDlgItem(kb,19),"Отмена");
                refresh(h,kb,mouse,&t,mode,keys);ShowWindow(kb,5);continue
            }
            18=>{
                text(hint,"Выберите комбинацию. Повторный клик снимает выбор.");
                text(GetDlgItem(kb,19),"Готово");
                ShowWindow(kb,5);continue
            }
            19=>{
                pending=false;
                ShowWindow(kb,0);
                text(status,"Настройте паузы через «+». Для запуска перейдите в нужное окно и нажмите горячую клавишу.");continue
            }
            100..=355=>{
                let k=(cmd-100) as u32;
                let note=if keys.contains(&k){"Клавиша занята управлением. Сначала измените запуск или стоп."}
                    else if !toggle(&mut t,k){"Все кнопки выбраны."}
                    else{"Нажмите «Готово», затем «+» для настройки задержек."};
                text(hint,note);text(status,note);refresh(h,kb,mouse,&t,0,keys);continue
            }
            12=>{text(status,"Остановлено.");continue}
            1|11=>{
                if keys[1]==0{text(status,"Сначала назначьте клавишу остановки.");continue}
                armed=false;
                if t.count==0{text(status,"Нажмите «Выбор действий» и выберите кнопки.");continue}
                ms=normalize_pause(delay,true);looping=GetWindowLongPtrW(repeat,-21)!=0;
                waiting=cmd==11;
                if waiting{ShowWindow(kb,0);ShowWindow(h,6);}
            }
            2=>waiting=false,
            3=>(),
            _=>continue
        }
        if !waiting{
            let fg=GetForegroundWindow();
            if fg==0||[h,kb,editor].contains(&fg)||(run.active()&&fg!=owner){
                run.release(&t,true);text(status,"Перейдите в другое окно перед запуском.");continue
            }
            owner=fg;
            if !run.advance(&t,clock){
                run.release(&t,true);text(status,"Ввод прерван. Проверьте доступность окна.");continue
            }
            if run.pos!=0{continue}
            if run.active()&&(!looping||(t.gaps[1..t.count].iter().all(|v|*v==0)&&t.lock[..t.count].iter().all(|v|*v))){
                text(status,"Удержание включено. Нажмите запуск ещё раз или стоп.");continue
            }
            if !looping{text(status,"Выполнено.");continue}
        }
        serial+=1;
        timer=SetTimer(h,serial,if waiting{3000}else{ms},0);
        if timer==0{run.release(&t,true);text(status,"Ошибка таймера.");}
    }
    run.release(&t,true);
    ExitProcess(0)
}
}
