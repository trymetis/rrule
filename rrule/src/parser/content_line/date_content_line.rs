use std::{collections::HashMap, str::FromStr};

use tracing::warn;

use crate::parser::{
    ParseError,
    datetime::{datestring_to_date, parse_timezone},
};
use jiff::ZonedDateTime;

use super::{content_line_parts::ContentLineCaptures, parameters::parse_parameters};

#[derive(Debug, Hash, PartialEq, Eq)]
pub enum DateParameter {
    Timezone,
    Value,
}

impl FromStr for DateParameter {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let param = match &s.to_uppercase()[..] {
            "TZID" => Self::Timezone,
            "VALUE" => Self::Value,
            _ => return Err(ParseError::UnrecognizedParameter(s.into())),
        };
        Ok(param)
    }
}

impl TryFrom<ContentLineCaptures<'_>> for Vec<ZonedDateTime> {
    type Error = ParseError;

    fn try_from(value: ContentLineCaptures) -> Result<Self, Self::Error> {
        let parameters: HashMap<DateParameter, String> = value
            .parameters
            .map(parse_parameters)
            .transpose()?
            .unwrap_or_default();

        let value_type = parameters.get(&DateParameter::Value);
        let whole_day =
            value_type.is_some_and(|value_type| value_type.eq_ignore_ascii_case("date"));
        match value_type.map(|val| val.to_ascii_lowercase()).as_deref() {
            // A whole day, read as midnight, floating unless a `TZID` is given, the same as
            // `DTSTART;VALUE=DATE`.
            Some("date" | "date-time") | None => {}
            Some("period") => {
                warn!(
                    "Parameter `PERIOD` is not supported for property name: `{}`. The dates will be interpreter with the `DATE-TIME` parameter instead.",
                    value.property_name
                );
            }
            Some(param) => {
                warn!(
                    "Encountered unexpected parameter `{param}` for property name: `{}`",
                    value.property_name
                );
            }
        }

        let timezone = parameters
            .get(&DateParameter::Timezone)
            .map(|tz| parse_timezone(tz))
            .transpose()?;
        let property = format!("{}", value.property_name);

        let mut dates = vec![];
        for val in value.value.split(',') {
            if val.is_empty() {
                continue;
            }
            if whole_day && val.len() > 8 {
                return Err(ParseError::ParameterValueMismatch {
                    parameter: "VALUE".into(),
                    parameter_value: value_type.cloned().unwrap_or_default(),
                    found_value: "DATE-TIME".into(),
                });
            }
            let datetime = datestring_to_date(val, timezone.as_ref(), &property)?;
            dates.push(datetime);
        }

        Ok(dates)
    }
}

#[cfg(test)]
mod tests {
    use crate::parser::content_line::PropertyName;
    use crate::tests::common::ymd_hms;
    use jiff::civil::date;

    use super::*;

    #[test]
    fn parses_date_content_line() {
        let tests = [
            (
                ContentLineCaptures {
                    property_name: PropertyName::RDate,
                    parameters: None,
                    value: "19970714T123000Z",
                },
                vec![ymd_hms(1997, 7, 14, 12, 30, 0)],
            ),
            (
                ContentLineCaptures {
                    property_name: PropertyName::RDate,
                    parameters: None,
                    value: "19970714T123000",
                },
                vec![
                    date(1997, 7, 14)
                        .at(12, 30, 0, 0)
                        .to_zoned_datetime(crate::floating())
                        .unwrap(),
                ],
            ),
            (
                ContentLineCaptures {
                    property_name: PropertyName::RDate,
                    parameters: Some("VALUE=DATE;TZID=UTC"),
                    value: "19970101,19970120,19970217,19970421",
                },
                vec![
                    ymd_hms(1997, 1, 1, 0, 0, 0),
                    ymd_hms(1997, 1, 20, 0, 0, 0),
                    ymd_hms(1997, 2, 17, 0, 0, 0),
                    ymd_hms(1997, 4, 21, 0, 0, 0),
                ],
            ),
        ];

        for (input, expected_output) in tests {
            let output = TryFrom::try_from(input);
            assert_eq!(output, Ok(expected_output));
        }
    }

    #[test]
    fn rejects_a_date_time_in_a_whole_day_value() {
        let input = ContentLineCaptures {
            property_name: PropertyName::ExDate,
            parameters: Some("VALUE=DATE"),
            value: "20260303,20260304T090000",
        };
        assert_eq!(
            Vec::<ZonedDateTime>::try_from(input),
            Err(ParseError::ParameterValueMismatch {
                parameter: "VALUE".into(),
                parameter_value: "DATE".into(),
                found_value: "DATE-TIME".into(),
            })
        );
    }
}
