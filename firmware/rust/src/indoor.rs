#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Model {
    #[default]
    Off,
    Dht11,
    Dht22,
}

impl Model {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "dht11" => Some(Self::Dht11),
            "dht22" => Some(Self::Dht22),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Dht11 => "dht11",
            Self::Dht22 => "dht22",
        }
    }

    fn start_micros(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Dht11 => 20_000,
            Self::Dht22 => 1_100,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    celsius_tenths: i16,
    humidity_tenths: u16,
}

impl Reading {
    pub(crate) fn fahrenheit(self) -> i32 {
        let numerator = i32::from(self.celsius_tenths) * 9 + 1600;
        (numerator + numerator.signum() * 25) / 50
    }

    pub(crate) fn humidity(self) -> u16 {
        (self.humidity_tenths + 5) / 10
    }
}

fn decode(model: Model, bytes: [u8; 5]) -> Option<Reading> {
    let [h0, h1, t0, t1, checksum] = bytes;
    if h0.wrapping_add(h1).wrapping_add(t0).wrapping_add(t1) != checksum {
        return None;
    }
    let (humidity_tenths, celsius_tenths) = match model {
        Model::Dht11 if h1 < 10 && t1 & 0x7f < 10 => {
            let whole = i16::from(t0);
            let signed_whole = if t1 & 0x80 == 0 { whole } else { -1 - whole };
            (
                u16::from(h0) * 10 + u16::from(h1),
                signed_whole * 10 + i16::from(t1 & 0x0f),
            )
        }
        Model::Dht22 => {
            let magnitude = i16::from_be_bytes([t0 & 0x7f, t1]);
            (
                u16::from_be_bytes([h0, h1]),
                if t0 & 0x80 == 0 {
                    magnitude
                } else {
                    -magnitude
                },
            )
        }
        _ => return None,
    };
    if humidity_tenths > 1000 || !(-400..=800).contains(&celsius_tenths) {
        return None;
    }
    Some(Reading {
        celsius_tenths,
        humidity_tenths,
    })
}

#[cfg(target_os = "espidf")]
pub(crate) use hardware::Indoor;

#[cfg(target_os = "espidf")]
mod hardware {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    use esp_idf_svc::{
        hal::{
            delay::Ets,
            gpio::{Gpio27, InputOutput, PinDriver},
            interrupt,
        },
        sys::{esp_timer_get_time, EspError},
    };

    use super::{decode, Model, Reading};

    pub(crate) struct Indoor {
        pin: PinDriver<'static, Gpio27, InputOutput>,
        model: Model,
        last_attempt: Instant,
        reading: Option<Reading>,
        status: &'static str,
    }

    impl Indoor {
        pub(crate) fn new(gpio: Gpio27, model: Model) -> Result<Self, EspError> {
            let mut pin = PinDriver::input_output_od(gpio)?;
            pin.set_high()?;
            Ok(Self {
                pin,
                model,
                last_attempt: Instant::now(),
                reading: None,
                status: initial_status(model),
            })
        }

        pub(crate) fn set_model(&mut self, model: Model) {
            if self.model != model {
                self.model = model;
                self.reading = None;
                self.status = initial_status(model);
            }
        }

        pub(crate) fn model(&self) -> Model {
            self.model
        }

        pub(crate) fn reading(&self) -> Option<Reading> {
            self.reading
        }

        pub(crate) fn status(&self) -> &'static str {
            self.status
        }

        pub(crate) fn tick(&mut self) {
            let interval = if self.status == "Waiting for indoor sensor" {
                2
            } else {
                10
            };
            if self.model == Model::Off
                || self.last_attempt.elapsed() < Duration::from_secs(interval)
            {
                return;
            }
            self.last_attempt = Instant::now();
            self.reading = self
                .read_frame()
                .and_then(|frame| decode(self.model, frame));
            self.status = if self.reading.is_some() {
                "Updated"
            } else {
                "No valid reading. Check wiring and sensor model."
            };
        }

        fn read_frame(&mut self) -> Option<[u8; 5]> {
            if self.pin.is_low() {
                return None;
            }
            self.pin.set_low().ok()?;
            let micros = self.model.start_micros();
            if self.model == Model::Dht11 {
                thread::sleep(Duration::from_micros(u64::from(micros)));
            } else {
                Ets::delay_us(micros);
            }
            // Protect only the short receive window. A missing response or a
            // line stuck high or low exits through the same bounded wait.
            interrupt::free(|| {
                self.pin.set_high().ok()?;
                self.pulse(true)?;
                self.pulse(false)?;
                self.pulse(true)?;
                let mut frame = [0_u8; 5];
                for byte in &mut frame {
                    for _ in 0..8 {
                        let low = self.pulse(false)?;
                        let high = self.pulse(true)?;
                        if !(25..=85).contains(&low) || !(12..=95).contains(&high) {
                            return None;
                        }
                        *byte = (*byte << 1) | u8::from(high >= 50);
                    }
                }
                Some(frame)
            })
        }

        fn pulse(&self, high: bool) -> Option<i64> {
            let start = unsafe { esp_timer_get_time() };
            loop {
                let elapsed = unsafe { esp_timer_get_time() } - start;
                if elapsed >= 120 {
                    return None;
                }
                if self.pin.is_high() != high {
                    return Some(elapsed);
                }
            }
        }
    }

    fn initial_status(model: Model) -> &'static str {
        if model == Model::Off {
            "Indoor sensor off"
        } else {
            "Waiting for indoor sensor"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(data: [u8; 4]) -> [u8; 5] {
        let sum = data.into_iter().fold(0u8, u8::wrapping_add);
        [data[0], data[1], data[2], data[3], sum]
    }

    #[test]
    fn decodes_the_selected_model() {
        let dht11 = frame([48, 2, 22, 5]);
        let dht22 = frame([1, 226, 0, 225]);
        for (model, bytes) in [(Model::Dht11, dht11), (Model::Dht22, dht22)] {
            let reading = decode(model, bytes).unwrap();
            assert_eq!(reading.celsius_tenths, 225);
            assert_eq!(reading.humidity_tenths, 482);
            assert_eq!((reading.fahrenheit(), reading.humidity()), (73, 48));
        }
        assert!(decode(Model::Dht11, dht22).is_none());
    }

    #[test]
    fn handles_negative_temperature_and_rejects_invalid_frames() {
        let cold = decode(Model::Dht22, frame([2, 0, 0x80, 200])).unwrap();
        assert_eq!((cold.celsius_tenths, cold.fahrenheit()), (-200, -4));
        assert!(decode(Model::Dht22, [1, 226, 0, 225, 0]).is_none());
        assert!(decode(Model::Dht11, frame([101, 0, 23, 0])).is_none());
        assert!(decode(Model::Off, frame([50, 0, 20, 0])).is_none());
    }
}
