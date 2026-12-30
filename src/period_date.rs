use crate::datatypes::Transaction;
use core::default::Default;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::{Date, Month, OffsetDateTime};

#[derive(Error, Debug)]
pub enum PeriodDateError {
    #[error("Fixed date is chosen but no date is given")]
    MissingFixedDate,
    #[error("Unknown period date type")]
    UnknownPeriodDateType,
    #[error("Cannot deduce inception date")]
    MissingInceptionDate,
    #[error("Try to create invalid date")]
    InvalidDate,
    #[error("Missing reference date")]
    MissingReferenceDate,
}

/// Period start or end date
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub enum PeriodDate {
    Inception,
    #[default]
    Today,
    Latest,
    FirstOfCurrentMonth,
    FirstOfCurrentYear,
    FirstOfMonth(i32, Month),
    FirstOfYear(i32),
    LastOfMonth(i32, Month),
    LastOfYear(i32),
    FixedDate(Date),
}

impl PeriodDate {
    pub fn new(date_type: &str, date: Option<Date>) -> Result<PeriodDate, PeriodDateError> {
        match date_type {
            "Inception" => Ok(PeriodDate::Inception),
            "Today" => Ok(PeriodDate::Today),
            "Latest" => Ok(PeriodDate::Latest),
            "FirstOfCurrentMonth" => Ok(PeriodDate::FirstOfCurrentMonth),
            "FirstOfCurrentYear" => Ok(PeriodDate::FirstOfCurrentYear),
            "FixedDate" => {
                if let Some(date) = date {
                    Ok(PeriodDate::FixedDate(date))
                } else {
                    Err(PeriodDateError::MissingFixedDate)
                }
            }
            "FirstOfMonth" => {
                if let Some(date) = date {
                    Ok(PeriodDate::FirstOfMonth(date.year(), date.month()))
                } else {
                    Err(PeriodDateError::MissingReferenceDate)
                }
            }
            "FirstOfYear" => {
                if let Some(date) = date {
                    Ok(PeriodDate::FirstOfYear(date.year()))
                } else {
                    Err(PeriodDateError::MissingReferenceDate)
                }
            }
            "LastOfMonth" => {
                if let Some(date) = date {
                    Ok(PeriodDate::LastOfMonth(date.year(), date.month()))
                } else {
                    Err(PeriodDateError::MissingReferenceDate)
                }
            }
            "LastOfYear" => {
                if let Some(date) = date {
                    Ok(PeriodDate::LastOfYear(date.year()))
                } else {
                    Err(PeriodDateError::MissingReferenceDate)
                }
            }
            _ => Err(PeriodDateError::UnknownPeriodDateType),
        }
    }

    pub fn date(
        &self,
        inception: Option<Date>,
        latest: Option<Date>,
    ) -> Result<Date, PeriodDateError> {
        match self {
            PeriodDate::Today => Ok(OffsetDateTime::now_utc().date()),
            PeriodDate::FirstOfCurrentMonth => {
                let today = OffsetDateTime::now_utc().date();
                Date::from_calendar_date(today.year(), today.month(), 1)
                    .map_err(|_| PeriodDateError::InvalidDate)
            }
            PeriodDate::FirstOfCurrentYear => {
                let today = OffsetDateTime::now_utc().date();
                Date::from_calendar_date(today.year(), Month::January, 1)
                    .map_err(|_| PeriodDateError::InvalidDate)
            }
            PeriodDate::FixedDate(date) => Ok(*date),
            PeriodDate::Inception => inception.ok_or(PeriodDateError::MissingInceptionDate),
            PeriodDate::FirstOfMonth(year, month) => {
                Date::from_calendar_date(*year, *month, 1).map_err(|_| PeriodDateError::InvalidDate)
            }
            PeriodDate::FirstOfYear(year) => Date::from_calendar_date(*year, Month::January, 1)
                .map_err(|_| PeriodDateError::InvalidDate),
            PeriodDate::LastOfYear(year) => Date::from_calendar_date(*year, Month::December, 31)
                .map_err(|_| PeriodDateError::InvalidDate),
            PeriodDate::LastOfMonth(year, month) => {
                Date::from_calendar_date(*year, *month, month.length(*year))
                    .map_err(|_| PeriodDateError::InvalidDate)
            }
            PeriodDate::Latest => Ok(latest.unwrap_or_else(|| OffsetDateTime::now_utc().date())),
        }
    }

    pub fn date_from_trades(&self, trades: &[Transaction]) -> Result<Date, PeriodDateError> {
        let inception = trades.iter().map(|t| t.cash_flow.date).min();
        self.date(inception, None)
    }
}
