use crate::{
    calc,
    date::{Date, DAY},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize)]
pub struct Rates {
    checked: i64,
    published: i64,
    quotes: BTreeMap<String, f64>,
}

impl Rates {
    pub fn due(&self, now: i64) -> bool {
        self.checked == 0 || now.saturating_sub(self.checked) >= DAY
    }

    pub fn check(&mut self, now: i64, fetch: impl FnOnce() -> Option<String>) {
        if !self.due(now) {
            return;
        }
        self.checked = now;
        if let Some(new) = fetch().and_then(|s| Self::ecb(&s, now)).filter(|n| n.published >= self.published) {
            *self = new;
        }
    }

    pub fn ecb(xml: &str, now: i64) -> Option<Self> {
        fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
            let value = tag.split_whitespace().find_map(|part| part.strip_prefix(key))?;
            let quote = value.chars().next()?;
            matches!(quote, '\'' | '"').then_some(())?;
            value[1..].split_once(quote).map(|p| p.0)
        }
        let mut tags = xml.split("<Cube").skip(1);
        let date = tags.find_map(|s| attr(s.split_once('>')?.0, "time="))?;
        let published = Date::parse(date)?.days();
        if !(0..=7).contains(&(now.div_euclid(DAY) - published)) {
            return None;
        }
        let mut quotes = BTreeMap::from([("EUR".into(), 1.)]);
        for s in tags {
            let tag = s.split_once('>')?.0;
            let code = attr(tag, "currency=")?;
            let rate = attr(tag, "rate=")?.parse::<f64>().ok()?;
            if !rate.is_finite() || rate <= 0. || code.len() != 3 || !code.bytes().all(|c| c.is_ascii_uppercase()) || quotes.insert(code.into(), rate).is_some() {
                return None;
            }
        }
        (quotes.len() > 1 && xml.contains("</Cube>")).then_some(Self { checked: now, published, quotes })
    }
}

fn unit(s: &str) -> Option<(&'static str, f64)> {
    Some(match s {
        "mm" | "millimeter" | "millimeters" => ("length", 0.001),
        "cm" | "centimeter" | "centimeters" => ("length", 0.01),
        "m" | "meter" | "meters" | "metre" | "metres" => ("length", 1.),
        "km" | "kilometer" | "kilometers" | "kilometres" => ("length", 1000.),
        "in" | "inch" | "inches" => ("length", 0.0254),
        "ft" | "foot" | "feet" => ("length", 0.3048),
        "yd" | "yard" | "yards" => ("length", 0.9144),
        "mi" | "mile" | "miles" => ("length", 1609.344),
        "mg" => ("mass", 0.001),
        "g" | "gram" | "grams" => ("mass", 1.),
        "kg" | "kilogram" | "kilograms" => ("mass", 1000.),
        "lb" | "lbs" | "pound" | "pounds" => ("mass", 453.59237),
        "oz" | "ounce" | "ounces" => ("mass", 28.349523125),
        "t" | "tonne" | "tonnes" => ("mass", 1e6),
        "ml" | "milliliter" | "milliliters" => ("volume", 1.),
        "l" | "liter" | "liters" | "litre" | "litres" => ("volume", 1000.),
        "cup" | "cups" => ("volume", 236.5882365),
        "gal" | "gallon" | "gallons" => ("volume", 3785.411784),
        "qt" | "quart" | "quarts" => ("volume", 946.352946),
        "pt" | "pint" | "pints" => ("volume", 473.176473),
        "tbsp" => ("volume", 14.78676478125),
        "tsp" => ("volume", 4.92892159375),
        "m2" | "m²" => ("area", 1.),
        "km2" | "km²" => ("area", 1e6),
        "cm2" | "cm²" => ("area", 1e-4),
        "ft2" | "ft²" | "sqft" => ("area", 0.09290304),
        "mi2" | "mi²" => ("area", 2589988.110336),
        "ha" | "hectare" | "hectares" => ("area", 10000.),
        "acre" | "acres" => ("area", 4046.8564224),
        "m/s" | "mps" => ("speed", 1.),
        "km/h" | "kmh" | "kph" => ("speed", 1. / 3.6),
        "mph" => ("speed", 0.44704),
        "kn" | "knots" => ("speed", 1852. / 3600.),
        "b" | "byte" | "bytes" => ("data", 1.),
        "bit" | "bits" => ("data", 0.125),
        "kb" => ("data", 1e3),
        "mb" => ("data", 1e6),
        "gb" => ("data", 1e9),
        "tb" => ("data", 1e12),
        "kib" => ("data", 1024.),
        "mib" => ("data", 1048576.),
        "gib" => ("data", 1073741824.),
        "tib" => ("data", 1099511627776.),
        "ms" => ("time", 0.001),
        "s" | "sec" | "second" | "seconds" => ("time", 1.),
        "min" | "minute" | "minutes" => ("time", 60.),
        "h" | "hr" | "hour" | "hours" => ("time", 3600.),
        "d" | "day" | "days" => ("time", 86400.),
        "wk" | "week" | "weeks" => ("time", 604800.),
        _ => return None,
    })
}

pub fn convert(query: &str, rates: &Rates, now: i64, comma: bool) -> Option<String> {
    let end = query.find(|c: char| !matches!(c, '+' | '-' | '.' | ',' | '0'..='9'))?;
    let number = &query[..end];
    let x = if comma { number.replace(',', ".") } else { calc::ungroup(number, ',', '.') }.parse::<f64>().ok()?;
    let rest = query[end..].replace('=', " = ");
    let mut parts = rest.split_whitespace();
    let from = parts.next()?.trim_start_matches('°').to_ascii_lowercase();
    if !matches!(parts.next()?.to_ascii_lowercase().as_str(), "in" | "to" | "=") {
        return None;
    }
    let target = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let to = target.trim_start_matches('°').to_ascii_lowercase();
    let (value, label) = if let Some((kind, a)) = unit(&from) {
        let (other, b) = unit(&to)?;
        if kind != other {
            return None;
        }
        (x * a / b, target.to_string())
    } else if matches!(from.as_str(), "c" | "f" | "k") {
        let c = match from.as_str() {
            "f" => (x - 32.) / 1.8,
            "k" => x - 273.15,
            _ => x,
        };
        let result = match to.as_str() {
            "c" => c,
            "f" => c * 1.8 + 32.,
            "k" => c + 273.15,
            _ => return None,
        };
        (result, if to == "k" { "K".into() } else { format!("°{}", to.to_ascii_uppercase()) })
    } else {
        if !(0..=7).contains(&now.div_euclid(DAY).saturating_sub(rates.published)) {
            return None;
        }
        let code = to.to_ascii_uppercase();
        let value = x * rates.quotes.get(&code)? / rates.quotes.get(&from.to_ascii_uppercase())?;
        (value, code)
    };
    value.is_finite().then(|| format!("{} {label}", calc::show(value, comma)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unit_families() {
        let c = |s| convert(s, &Rates::default(), 0, false);
        for (q, v) in [
            ("5 km in mi", "3.1068559612 mi"),
            ("72 f to c", "22.2222222222 °C"),
            ("-40°C=F", "-40 °F"),
            ("3 cups to ml", "709.7647095 ml"),
            ("1 lb = g", "453.59237 g"),
            ("1 ha in m²", "10000 m²"),
            ("36 km/h to m/s", "10 m/s"),
            ("1 MiB = KB", "1048.576 KB"),
            ("1.5 h in min", "90 min"),
            ("1 in in cm", "2.54 cm"),
        ] {
            assert_eq!(c(q).as_deref(), Some(v), "{q}")
        }
        for q in ["2 km to kg", "1 m to min", "5 l to ft", "1 cup =", "1 km in mi extra", "5 usd to sek"] {
            assert_eq!(c(q), None)
        }
    }
    #[test]
    fn conversion_separators_follow_locale() {
        let rates = Rates::default();
        let c = |s, comma| convert(s, &rates, 0, comma);
        assert_eq!(c("1,000 km in mi", false), c("1000 km in mi", false));
        assert_eq!(c("1,000.5 km in m", false).as_deref(), Some("1000500 m"));
        assert_eq!(c("1,000 km in m", true).as_deref(), Some("1000 m"));
        assert_eq!(c("1,5 h in min", true).as_deref(), Some("90 min"));
        assert_eq!(c("1,5 h in min", false), None);
    }
    #[test]
    fn ecb_dates_and_retries() {
        let day = Date::new(2025, 2, 1).at(0);
        let xml = r#"<Cube><Cube time='2025-02-01'><Cube currency='USD' rate='2'/><Cube currency="SEK" rate="21"/></Cube></Cube>"#;
        let mut rates = Rates::default();
        rates.check(day, || Some(xml.into()));
        rates.check(day + DAY - 1, || panic!());
        rates.check(day + DAY, || None);
        assert!(!rates.due(day + DAY + 1));
        assert_eq!(convert("20 usd in sek", &rates, day + 7 * DAY, false).as_deref(), Some("210 SEK"));
        assert_eq!(convert("1 eur in usd", &rates, day, false).as_deref(), Some("2 USD"));
        assert_eq!(convert("20 usd in sek", &rates, day + 8 * DAY, false), None);
        assert!(Rates::ecb(&xml.replace("21", "NaN"), day).is_none());
        assert!(Rates::ecb(xml, day - 1).is_none());
    }
}
