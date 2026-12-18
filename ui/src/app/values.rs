//! The values a command asks for in the palette (ui/spec.html, Palette and keys, "Values in the
//! palette"), read and refused before anything runs.

/// The universe is 2^62 cells a side: a count is at most that, a coordinate within half of it.
pub const MAX_COUNT: u128 = 1 << 62;
pub const HALF: i128 = 1 << 61;
/// The end of the count: the last generation a universe runs to. The readout says ∞ there, and
/// nothing steps past it.
pub const END: u64 = 1 << 62;

/// A generation as the readout writes it: grouped digits, or ∞ at the end of the count.
pub fn generation(g: u64) -> String {
  if g >= END {
    "∞".into()
  } else {
    group(g)
  }
}

/// Why a value was not taken: the sentence's middle part.
pub type Why = String;

fn digits(s: &str) -> Result<u128, Why> {
  let t: String = s.chars().filter(|c| *c != ',' && *c != '_').collect();
  if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
    return Err(format!("{s} is not a whole number"));
  }
  t.parse::<u128>().map_err(|_| format!("{s} is past 2^62"))
}

fn factor(s: &str) -> Result<u128, Why> {
  let s = s.trim();
  if s.is_empty() {
    return Err("a number is missing".into());
  }
  if s.starts_with('-') {
    return Err(format!("{s} is negative"));
  }
  if s.contains('.') && !s.contains(['e', 'E']) {
    return Err(format!("{s} is a fraction"));
  }
  if let Some((b, e)) = s.split_once('^') {
    let (b, e) = (digits(b)?, digits(e)?);
    if e > 126 {
      return Err(format!("{s} is past 2^62"));
    }
    return b.checked_pow(e as u32).ok_or_else(|| format!("{s} is past 2^62"));
  }
  if let Some((m, e)) = s.split_once(['e', 'E']) {
    let e = digits(e)?;
    // a mantissa with a point: 1.5e6
    let (whole, frac) = m.split_once('.').unwrap_or((m, ""));
    let (w, f) = (digits(whole)?, if frac.is_empty() { 0 } else { digits(frac)? });
    if (frac.len() as u128) > e {
      return Err(format!("{s} is a fraction"));
    }
    let scale = 10u128.checked_pow((e - frac.len() as u128) as u32).ok_or_else(|| format!("{s} is past 2^62"))?;
    let m = w.checked_mul(10u128.pow(frac.len() as u32)).and_then(|x| x.checked_add(f)).ok_or_else(|| format!("{s} is past 2^62"))?;
    return m.checked_mul(scale).ok_or_else(|| format!("{s} is past 2^62"));
  }
  digits(s)
}

/// A count of generations: `65536`, `2^16`, `1e6`, `272*16`, `16 ticks` (with the pattern's
/// tick). A fraction, a negative, anything over 2^62 is refused.
/// A speed of `2^e` generations a second as the readout says it: `64 gen/s`, and below one a
/// second its fraction, `1/4 gen/s`, never a rate rounded to 0.
pub fn per_second(e: i32) -> String {
  if e >= 0 {
    format!("{} gen/s", group(1u64 << e.min(62)))
  } else {
    format!("1/{} gen/s", 1u64 << (-e).min(62))
  }
}

/// Below one generation a second, the wait between two: `a generation every 4 s`.
pub fn every(e: i32) -> Option<String> {
  (e < 0).then(|| format!("a generation every {} s", 1u64 << (-e).min(62)))
}

/// A number of generations a second below one, as a person writes it: a fraction, `1/4`, or a
/// decimal, `0.25`; `None` for anything else (a count is read by [`count`]).
pub fn fraction(text: &str) -> Option<f64> {
  let t = text.trim();
  let g = match t.split_once('/') {
    Some((a, b)) => a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok().filter(|b| *b > 0.0)?,
    None if t.contains('.') && !t.contains(',') => t.parse::<f64>().ok()?,
    None => return None,
  };
  (g > 0.0 && g.is_finite()).then_some(g)
}

pub fn count(text: &str, tick: Option<u64>) -> Result<u64, Why> {
  let mut t = text.trim().to_ascii_lowercase();
  let mut ticks = false;
  for suffix in ["ticks", "tick"] {
    if let Some(r) = t.strip_suffix(suffix) {
      t = r.trim().to_string();
      ticks = true;
      break;
    }
  }
  if t.is_empty() {
    return Err("no count was given".into());
  }
  let mut n: u128 = 1;
  for f in t.split(['*', '×']) {
    n = n.checked_mul(factor(f)?).ok_or_else(|| format!("{text} is past 2^62"))?;
    if n > MAX_COUNT {
      return Err(format!("{} is past 2^62", text.trim()));
    }
  }
  if ticks {
    let k = tick.ok_or_else(|| "the pattern has no tick; set it with Set the pattern's tick".to_string())?;
    n = n.checked_mul(k as u128).ok_or_else(|| format!("{text} is past 2^62"))?;
  }
  if n > MAX_COUNT {
    return Err(format!("{} is past 2^62", text.trim()));
  }
  Ok(n as u64)
}

fn coordinate(s: &str) -> Result<i64, Why> {
  let s = s.trim();
  // terms added and taken away, as the readout writes a cell near the edge: `2^61-1`, `-2^61+5`
  let mut v: i128 = 0;
  let mut rest = s;
  let mut first = true;
  while !rest.is_empty() {
    let (neg, r) = match rest.strip_prefix(['-', '\u{2212}']) {
      Some(r) => (true, r),
      None => match rest.strip_prefix('+') {
        Some(r) => (false, r),
        None if first => (false, rest),
        None => return Err(format!("{s} is not a coordinate")),
      },
    };
    first = false;
    // (an exponent's own sign is not a term's: `1e6` has none, and a count takes no negative)
    let end = r.char_indices().skip(1).find(|&(_, c)| c == '+' || c == '-' || c == '\u{2212}').map_or(r.len(), |(i, _)| i);
    let t = count(&r[..end], None).map_err(|w| w.replace("is past 2^62", "is outside the universe"))? as i128;
    v += if neg { -t } else { t };
    rest = r[end..].trim_start();
  }
  if !(-HALF..HALF).contains(&v) {
    return Err(format!("{s} is outside the universe, whose cells run from -2^61 to 2^61"));
  }
  Ok(v as i64)
}

/// A cell: `x,y`, each as a count is written, either negative.
pub fn cell(text: &str) -> Result<(i64, i64), Why> {
  let (x, y) = text.split_once(',').ok_or_else(|| format!("{} is not a cell; write it x,y", text.trim()))?;
  Ok((coordinate(x)?, coordinate(y)?))
}

/// A count that must be a power of two (the generations of a frame): its exponent.
pub fn power_of_two(text: &str) -> Result<u32, Why> {
  let n = count(text, None)?;
  if n == 0 || !n.is_power_of_two() {
    return Err(format!("{} is not a power of two", text.trim()));
  }
  Ok(n.trailing_zeros())
}

/// What a soup is asked as: its size (width, height), its rule and its seed, where given.
pub type SoupAsked = ((u32, u32), Option<String>, Option<u64>);

/// A soup's size, rule and seed: `512` (a square), `2560x1440`, `512 B3/S23`, `512 B3/S23 7`.
pub fn soup(text: &str) -> Result<SoupAsked, Why> {
  let mut words = text.split_whitespace();
  let size = words.next().ok_or_else(|| "no side was given".to_string())?;
  let side = |s: &str| -> Result<u32, Why> {
    let n = count(s, None)?;
    if !(1..=65536).contains(&n) {
      return Err(format!("a side of {n} cells; a soup is 1 to 65,536 cells a side"));
    }
    Ok(n as u32)
  };
  let size = match size.split_once(['x', 'X', '×']) {
    Some((w, h)) => (side(w)?, side(h)?),
    None => (side(size)?, side(size)?),
  };
  let rule = words.next().map(str::to_string);
  let seed = match words.next() {
    Some(s) => Some(count(s.trim_start_matches("seed"), None)?),
    None => None,
  };
  Ok((size, rule, seed))
}

/// A soup's size as `soup` reads it: one side for a square.
pub fn soup_size((w, h): (u32, u32)) -> String {
  if w == h {
    w.to_string()
  } else {
    format!("{w}x{h}")
  }
}

/// A number with at most `places` decimals, trailing zeros dropped: 1.5, 2.828.
pub fn decimal(x: f64, places: usize) -> String {
  let s = format!("{x:.places$}");
  if s.contains('.') {
    s.trim_end_matches('0').trim_end_matches('.').to_string()
  } else {
    s
  }
}

/// A scale by name, as `log2` of cells a pixel in 256ths of a power of two (negative: pixels a
/// cell, a whole number): `3 pixels a cell`, `3 px`, `1.5 cells a pixel`, `1.5`, `2^10.5`.
pub fn scale(text: &str) -> Result<i64, Why> {
  let t = text.trim().to_lowercase();
  let num = |s: &str| -> Result<f64, Why> { s.trim().replace(',', "").parse::<f64>().map_err(|_| format!("{} is not a scale", text.trim())) };
  for suffix in ["pixels a cell", "pixel a cell", "px a cell", "px"] {
    if let Some(n) = t.strip_suffix(suffix) {
      let n = num(n)?;
      if n < 1.0 || n.fract() != 0.0 || n > 64.0 {
        return Err("above one pixel a cell a scale is a whole number of pixels, 1 to 64".into());
      }
      return Ok(-(n as i64));
    }
  }
  let t = t.trim_end_matches("cells a pixel").trim_end_matches("cell a pixel").trim();
  let z = match t.split_once('^') {
    Some((b, e)) if b.trim() == "2" => num(e)?,
    Some(_) => return Err(format!("{} is not a scale", text.trim())),
    None => {
      let c = num(t)?;
      if c <= 0.0 {
        return Err(format!("{} is not a scale", text.trim()));
      }
      c.log2()
    }
  };
  if !(0.0..=62.0).contains(&z) {
    return Err("a scale is 1 to 2^62 cells a pixel, or 1 to 64 pixels a cell".into());
  }
  Ok((z * 256.0).round() as i64)
}

/// Digits grouped by threes: 1,048,576.
/// A time in four characters, as the frames' line has it: 2.68, 12.3, 123
pub fn four(ms: f64) -> String {
  if ms < 9.995 {
    format!("{ms:.2}")
  } else if ms < 99.95 {
    format!("{ms:.1}")
  } else {
    format!("{:.0}", ms.min(9999.0))
  }
}

/// A signed number with its thousands grouped: -1,024.
/// `n` as a power of two and what it lies off it, `2^61-1`, `-2^61`, where it is far out (2^32
/// or more) and near one (within 2^16): exact, as a coordinate is typed, and a third as long as
/// its digits. `minus` is the sign written.
pub fn near_power(n: i128, minus: char) -> Option<String> {
  let a = n.unsigned_abs();
  if a < 1 << 32 {
    return None;
  }
  let k = 128 - a.leading_zeros();
  for e in [k - 1, k] {
    let d = a as i128 - (1i128 << e);
    if d.unsigned_abs() <= 1 << 16 {
      let sign = if n < 0 { minus.to_string() } else { String::new() };
      // the offset as it adds to the signed power
      let d = if n < 0 { -d } else { d };
      let off = match d.cmp(&0) {
        std::cmp::Ordering::Equal => String::new(),
        std::cmp::Ordering::Greater => format!("+{d}"),
        std::cmp::Ordering::Less => format!("{minus}{}", d.unsigned_abs()),
      };
      return Some(format!("{sign}2^{e}{off}"));
    }
  }
  None
}

/// A coordinate as the readout writes it: near a power of two far out, as one ([`near_power`]),
/// else its digits.
pub fn coord(n: i64) -> String {
  near_power(n as i128, '-').unwrap_or_else(|| n.to_string())
}

pub fn group_signed(n: i64) -> String {
  if n < 0 {
    format!("-{}", group(n.unsigned_abs()))
  } else {
    group(n as u64)
  }
}

/// A number in groups of three digits, `4,611,686,018,427,387,904`: a count or a population (a
/// universe full of live cells holds 2^124 of them).
pub fn group(n: impl Into<u128>) -> String {
  let s = n.into().to_string();
  let mut out = String::with_capacity(s.len() + s.len() / 3);
  for (i, c) in s.chars().enumerate() {
    if i > 0 && (s.len() - i).is_multiple_of(3) {
      out.push(',');
    }
    out.push(c);
  }
  out
}

/// A rate as the state line prints it: grouped below a million, else `1.4 × 10^14` with the
/// exponent as raised digits (the face has no superscripts: [`Raised`]).
/// `n` as an ordinal in digits: 1st, 2nd, 3rd, 4th, 11th, 21st.
pub fn ordinal(n: u64) -> String {
  let suffix = match (n % 10, n % 100) {
    (_, 11..=13) => "th",
    (1, _) => "st",
    (2, _) => "nd",
    (3, _) => "rd",
    _ => "th",
  };
  format!("{n}{suffix}")
}

pub fn rate(r: f64) -> String {
  if !r.is_finite() || r <= 0.0 {
    return "0".into();
  }
  // below one a second, two decimals at most: never a rate rounded to 0
  if r < 1.0 {
    let t = format!("{r:.2}");
    return t.trim_end_matches('0').trim_end_matches('.').to_string();
  }
  if r < 1e6 {
    return group(r.round() as u64);
  }
  let e = r.log10().floor() as i32;
  format!("{:.1} × 10^{e}", r / 10f64.powi(e))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn speeds_below_one_a_second_are_fractions_never_zero() {
    assert_eq!(per_second(6), "64 gen/s");
    assert_eq!(per_second(0), "1 gen/s");
    assert_eq!(per_second(-1), "1/2 gen/s");
    assert_eq!(per_second(-4), "1/16 gen/s");
    assert_eq!((every(0), every(-2).as_deref()), (None, Some("a generation every 4 s")));
    assert_eq!((fraction("1/4"), fraction(" 0.5 "), fraction("1 / 16")), (Some(0.25), Some(0.5), Some(0.0625)));
    for not in ["4,096", "64", "2^10", "1/0", "-1/2", "max", ""] {
      assert_eq!(fraction(not), None, "{not:?} is no fraction");
    }
    assert_eq!((rate(0.25), rate(0.5), rate(0.0625), rate(0.0)), ("0.25".to_string(), "0.5".to_string(), "0.06".to_string(), "0".to_string()));
  }

  #[test]
  fn counts() {
    assert_eq!(count("65536", None), Ok(65536));
    assert_eq!(count("2^16", None), Ok(65536));
    assert_eq!(count("1e6", None), Ok(1_000_000));
    assert_eq!(count("272*16", None), Ok(4352));
    assert_eq!(count("16 ticks", Some(272)), Ok(4352));
    assert_eq!(count("1,048,576", None), Ok(1 << 20));
    assert!(count("1.5", None).is_err());
    assert!(count("-4", None).is_err());
    assert!(count("2^63", None).is_err());
    assert!(count("16 ticks", None).is_err());
    assert_eq!(count("2^62", None), Ok(1 << 62));
  }

  #[test]
  fn cells() {
    assert_eq!(cell("1024,-7"), Ok((1024, -7)));
    assert_eq!(cell("2^40,0"), Ok((1 << 40, 0)));
    assert_eq!(cell("-2^40, 3"), Ok((-(1 << 40), 3)));
    assert!(cell("2^61,0").is_err());
    assert!(cell("12").is_err());
    // terms, as the readout writes a cell near the edge
    assert_eq!(cell("2^61-1,-2^61"), Ok((HALF as i64 - 1, -HALF as i64)));
    assert_eq!(cell("-2^61+5, 2^40 - 3"), Ok((-HALF as i64 + 5, (1 << 40) - 3)));
    assert_eq!(cell("\u{2212}7,1+2"), Ok((-7, 3)));
    assert!(cell("2^61-1+1,0").is_err(), "outside, however it is summed");
    assert!(cell("1--,0").is_err());
  }

  /// spec: view.goto
  #[test]
  fn near_powers_are_written_short_and_read_back() {
    assert_eq!(near_power(5, '-'), None, "small numbers keep their digits");
    assert_eq!(near_power((1 << 40) + (1 << 20), '-'), None, "and those far from a power");
    for (n, t) in [(HALF - 1, "2^61-1"), (-HALF, "-2^61"), (-HALF + 5, "-2^61+5"), ((1 << 40) - 3, "2^40-3"), ((1 << 32) + 65536, "2^32+65536"), ((1 << 62) - 1, "2^62-1")] {
      assert_eq!(near_power(n, '-').as_deref(), Some(t), "{n}");
      if n.abs() < HALF || n == -HALF {
        assert_eq!(cell(&format!("{t},0")).map(|c| c.0 as i128), Ok(n), "{t} read back");
      }
    }
    assert_eq!(coord(-3), "-3");
    assert_eq!(coord(HALF as i64 - 1), "2^61-1");
  }

  #[test]
  fn rates() {
    assert_eq!(rate(1310.2), "1,310");
    assert_eq!(rate(1.4e14), "1.4 × 10^14");
    assert_eq!(group(1048576u64), "1,048,576");
  }
}
