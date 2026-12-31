//! Writes the letters of a host name in ASCII (Punycode, RFC 3492).

const BASE: u32 = 36;
const LOWEST_THRESHOLD: u32 = 1;
const HIGHEST_THRESHOLD: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
/// The first code point that is not ASCII.
const INITIAL_CODE: u32 = 128;

/// `label` in Punycode, without the prefix `xn--`. `None` if it is too long for that.
pub(super) fn encode(label: &str) -> Option<String> {
    let mut output: String = label.chars().filter(char::is_ascii).collect();
    let basic = u32::try_from(output.len()).ok()?;
    let total = u32::try_from(label.chars().count()).ok()?;
    if basic > 0 {
        output.push('-');
    }
    let mut handled = basic;
    let mut code = INITIAL_CODE;
    let mut delta = 0_u32;
    let mut bias = INITIAL_BIAS;
    while handled < total {
        let next = label
            .chars()
            .map(u32::from)
            .filter(|candidate| *candidate >= code)
            .min()?;
        delta = delta.checked_add((next - code).checked_mul(handled + 1)?)?;
        code = next;
        for character in label.chars().map(u32::from) {
            if character < code {
                delta = delta.checked_add(1)?;
            } else if character == code {
                push_number(&mut output, delta, bias);
                bias = adapted(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        code += 1;
    }
    Some(output)
}

/// Writes `number` with digits whose weight depends on `bias`.
fn push_number(output: &mut String, number: u32, bias: u32) {
    let mut rest = number;
    let mut position = BASE;
    loop {
        let threshold = position
            .saturating_sub(bias)
            .clamp(LOWEST_THRESHOLD, HIGHEST_THRESHOLD);
        if rest < threshold {
            break;
        }
        let range = BASE - threshold;
        output.push(digit(threshold + (rest - threshold) % range));
        rest = (rest - threshold) / range;
        position += BASE;
    }
    output.push(digit(rest));
}

/// The digits are `a` to `z` and then `0` to `9`.
fn digit(value: u32) -> char {
    char::from_digit((value + 10) % BASE, BASE).unwrap_or('a')
}

/// The bias for the next number.
fn adapted(delta: u32, points: u32, is_first: bool) -> u32 {
    let mut delta = if is_first { delta / DAMP } else { delta / 2 };
    delta += delta / points;
    let mut position = 0;
    while delta > (BASE - LOWEST_THRESHOLD) * HIGHEST_THRESHOLD / 2 {
        delta /= BASE - LOWEST_THRESHOLD;
        position += BASE;
    }
    position + (BASE - LOWEST_THRESHOLD + 1) * delta / (delta + SKEW)
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn known_names_are_written_as_browsers_do() {
        for (label, expected) in [
            ("müller", "mller-kva"),
            ("bücher", "bcher-kva"),
            ("münchen", "mnchen-3ya"),
            ("straße", "strae-oqa"),
            ("ü", "tda"),
            ("aäoöuü", "aou-qla5gqb"),
            ("пример", "e1afmkfd"),
            ("例え", "r8jz45g"),
            ("他们为什么不说中文", "ihqwcrb4cv8a8dqg056pqjye"),
        ] {
            assert_eq!(encode(label).as_deref(), Some(expected), "{label}");
        }
    }
}
