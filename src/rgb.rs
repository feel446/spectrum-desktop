use super::*;
use std::{
    io::{Read, Write},
    net::TcpStream,
};
type Res<T> = Result<T, String>;
fn packet(s: &mut TcpStream, id: u32, cmd: u32, data: &[u8]) -> Res<()> {
    let mut v = b"ORGB".to_vec();
    for n in [id, cmd, data.len() as u32] {
        v.extend(n.to_le_bytes());
    }
    v.extend(data);
    s.write_all(&v).map_err(|e| e.to_string())
}
fn query(s: &mut TcpStream, id: u32, cmd: u32) -> Res<Vec<u8>> {
    packet(s, id, cmd, &[])?;
    let mut h = [0; 16];
    s.read_exact(&mut h).map_err(|e| e.to_string())?;
    if &h[..4] != b"ORGB" || h[8..12] != cmd.to_le_bytes() {
        return Err("Неверный ответ OpenRGB".into());
    }
    let n = u32::from_le_bytes(h[12..].try_into().unwrap());
    if n > 4194304 {
        return Err("Слишком большой ответ OpenRGB".into());
    }
    let mut buf = vec![0; n as usize];
    s.read_exact(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}
struct Data<'a>(&'a [u8]);
impl<'a> Data<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn n(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
    fn field(&mut self) -> Option<&'a [u8]> {
        let n = self.n()?;
        self.take(n)
    }
}
fn parse(bytes: &[u8]) -> Option<(String, usize)> {
    let mut d = Data(bytes);
    d.take(8)?;
    let name = String::from_utf8_lossy(d.field()?)
        .trim_end_matches('\0')
        .to_string();
    for _ in 0..4 {
        d.field()?;
    }
    let modes = d.n()?;
    d.take(4)?;
    for _ in 0..modes {
        d.field()?;
        d.take(36)?;
        let n = d.n()?;
        d.take(n * 4)?;
    }
    for _ in 0..d.n()? {
        d.field()?;
        d.take(16)?;
        d.field()?;
    }
    for _ in 0..d.n()? {
        d.field()?;
        d.take(4)?;
    }
    let count = d.n()?;
    d.take(count * 4)?;
    Some((name, count))
}
fn colors(rgb: u32, n: usize, level: u32) -> Vec<u8> {
    let mut data = ((6 + 4 * n) as u32).to_le_bytes().to_vec();
    data.extend((n as u16).to_le_bytes());
    for _ in 0..n {
        for shift in [16, 8, 0] {
            data.push((((rgb >> shift) & 255) * level.min(100) / 100) as u8);
        }
        data.push(0);
    }
    data
}
pub fn sync(s: &Value, apply: bool) -> Res<String> {
    let timeout = Duration::from_secs(1);
    let mut sock = TcpStream::connect_timeout(&([127, 0, 0, 1], 6742).into(), timeout)
        .map_err(|_| "Запусти локальный сервер OpenRGB на порту 6742")?;
    sock.set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    sock.set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    let n = u32::from_le_bytes(
        query(&mut sock, 0, 0)?
            .try_into()
            .map_err(|_| "Нет ответа OpenRGB")?,
    );
    if n == 0 {
        return Ok("OpenRGB подключён · нет устройств".into());
    }
    let mut list = vec![];
    for id in 0..n.min(128) {
        let (name, count) =
            parse(&query(&mut sock, id, 1)?).ok_or("Неизвестный формат устройства OpenRGB")?;
        if apply && count > 0 {
            packet(&mut sock, id, 1100, &[])?;
            packet(
                &mut sock,
                id,
                1050,
                &colors(
                    themes::THEMES[themes::index(s)].3,
                    count,
                    s["rgb_power"].as_u64().unwrap_or(60) as u32,
                ),
            )?;
        }
        list.push(format!("{name} · {count} LED"));
    }
    Ok(list.join(", "))
}
#[test]
fn frame() {
    assert_eq!(
        colors(0x102030, 1, 50),
        vec![10, 0, 0, 0, 1, 0, 8, 16, 24, 0]
    );
    assert!(parse(&[0; 7]).is_none());
}
#[test]
#[ignore]
fn discover() {
    println!("{}", sync(&json!({}), false).unwrap());
}
