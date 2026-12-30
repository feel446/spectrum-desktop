use super::*;
use std::os::windows::process::CommandExt;
fn fetch(url: String) -> Option<Value> {
    let bin = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe");
    let res = Command::new(bin)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "-fsS",
            "--max-time",
            "9",
            "--max-filesize",
            "262144",
            &url,
        ])
        .output()
        .ok()?;
    if !res.status.success() {
        return None;
    }
    serde_json::from_slice(&res.stdout).ok()
}
fn update(city: &str) -> Option<Value> {
    let encoded = city
        .bytes()
        .map(|b| format!("%{b:02X}"))
        .collect::<String>();
    let hits = fetch(format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={encoded}&count=1&language=ru"
    ))?;
    let here = &hits["results"][0];
    let lat = here["latitude"].as_f64()?;
    let lon = here["longitude"].as_f64()?;
    let res=fetch(format!("https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,apparent_temperature"))?;
    let c = &res["current"];
    Some(
        json!({"query":city,"City":here["name"],"Temp":c["temperature_2m"].as_f64()?,"Feels":c["apparent_temperature"].as_f64()?,"Fetched":Local::now().format("%d.%m %H:%M").to_string(),"at":Local::now().timestamp()}),
    )
}
pub fn start(s: &Value) {
    let city = txt(&s["weather_city"])
        .trim()
        .chars()
        .take(80)
        .collect::<String>();
    if city.is_empty() || s["widgets"]["weather"] != true {
        return;
    }
    std::thread::spawn(move || loop {
        let current = load("weather.json");
        let age = Local::now().timestamp() - current["at"].as_i64().unwrap_or(0);
        if current["query"] != city || !(0..1800).contains(&age) {
            if let Some(data) = update(&city) {
                let _ = save("weather.json", &data);
            }
        }
        std::thread::sleep(Duration::from_secs(300));
    });
}
#[test]
#[ignore]
fn live_forecast() {
    assert!(update("Москва").unwrap()["Temp"].is_number());
}
