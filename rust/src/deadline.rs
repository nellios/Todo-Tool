use windows::Win32::{
    Foundation::*,
    System::{SystemInformation::GetLocalTime, Time::*},
};

pub fn days(year: u16, month: u16) -> u16 {
    match month {
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}
pub fn date(value: &str) -> Result<Option<(u16, u16, u16)>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let parts: Vec<_> = value.split(['-', '/']).collect();
    let invalid = || "日期无效，请输入 yyyy-MM-dd 或留空".to_string();
    if parts.len() != 3 {
        return Err(invalid());
    }
    let year = parts[0].parse::<u16>().map_err(|_| invalid())?;
    let month = parts[1].parse::<u16>().map_err(|_| invalid())?;
    let day = parts[2].parse::<u16>().map_err(|_| invalid())?;
    if !(1601..=9999).contains(&year) || day == 0 || day > days(year, month) {
        return Err(invalid());
    }
    Ok(Some((year, month, day)))
}
pub fn time(value: &str) -> Result<(u16, u16), String> {
    let value = value.trim();
    let invalid = || "时间格式应为 09:30 或 18:00".to_string();
    let Some((hour, minute)) = value.split_once(':') else {
        return Err(invalid());
    };
    if hour.is_empty()
        || hour.len() > 2
        || minute.len() != 2
        || !hour
            .bytes()
            .chain(minute.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let hour = hour.parse::<u16>().map_err(|_| invalid())?;
    let minute = minute.parse::<u16>().map_err(|_| invalid())?;
    if hour >= 24 || minute >= 60 {
        return Err(invalid());
    }
    Ok((hour, minute))
}
pub fn compose(date_text: &str, time_text: &str) -> Result<Option<i64>, String> {
    let Some((year, month, day)) = date(date_text)? else {
        return Ok(None);
    };
    let (hour, minute) = time(time_text)?;
    let local = SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        ..Default::default()
    };
    unsafe {
        let mut utc = SYSTEMTIME::default();
        TzSpecificLocalTimeToSystemTime(None, &local, &mut utc)
            .map_err(|error| error.to_string())?;
        let mut roundtrip = SYSTEMTIME::default();
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut roundtrip)
            .map_err(|error| error.to_string())?;
        if [year, month, day, hour, minute]
            != [
                roundtrip.wYear,
                roundtrip.wMonth,
                roundtrip.wDay,
                roundtrip.wHour,
                roundtrip.wMinute,
            ]
        {
            return Err("本地时区跳过了这个时间，请调整".into());
        }
        let mut file = FILETIME::default();
        SystemTimeToFileTime(&utc, &mut file).map_err(|error| error.to_string())?;
        Ok(Some(
            (((file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64) / 10_000_000) as i64
                - 11_644_473_600,
        ))
    }
}
pub fn fields(seconds: Option<i64>) -> (String, String) {
    let local = seconds.and_then(|seconds| {
        let ticks = u64::try_from(seconds.checked_add(11_644_473_600)?)
            .ok()?
            .checked_mul(10_000_000)?;
        let file = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        let mut utc = SYSTEMTIME::default();
        let mut local = SYSTEMTIME::default();
        unsafe {
            FileTimeToSystemTime(&file, &mut utc).ok()?;
            SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
        }
        Some(local)
    });
    if let Some(local) = local {
        (
            format!("{:04}-{:02}-{:02}", local.wYear, local.wMonth, local.wDay),
            format!("{:02}:{:02}", local.wHour, local.wMinute),
        )
    } else {
        let now = unsafe { GetLocalTime() };
        let minute = (now.wHour * 60 + now.wMinute) / 5 * 5 + 5;
        (
            String::new(),
            format!("{:02}:{:02}", (minute / 60) % 24, minute % 60),
        )
    }
}
pub fn today() -> (u16, u16, u16) {
    let now = unsafe { GetLocalTime() };
    (now.wYear, now.wMonth, now.wDay)
}
pub fn weekday(year: u16, month: u16) -> u16 {
    let mut file = FILETIME::default();
    let mut normalized = SYSTEMTIME::default();
    let first = SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDay: 1,
        ..Default::default()
    };
    unsafe {
        if SystemTimeToFileTime(&first, &mut file).is_ok()
            && FileTimeToSystemTime(&file, &mut normalized).is_ok()
        {
            normalized.wDayOfWeek
        } else {
            0
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_and_invalid_deadlines() {
        assert_eq!(date("2024-02-29").unwrap(), Some((2024, 2, 29)));
        for value in [
            "2023-02-29",
            "1900-02-29",
            "2024-13-01",
            "2024-00-01",
            "2024-04-31",
            "2024-02-00",
            "x",
        ] {
            assert!(date(value).is_err(), "{value}")
        }
        assert!(date("2000-02-29").is_ok());
        assert_eq!(compose(" ", "invalid").unwrap(), None);
        for value in ["24:00", "23:60", "09:3", "-1:00", "09:00:00", "九:00"] {
            assert!(time(value).is_err(), "{value}")
        }
        assert_eq!(time("9:03").unwrap(), (9, 3));
        let seconds = compose("2024-02-29", "12:34").unwrap().unwrap();
        assert_eq!(fields(Some(seconds)), ("2024-02-29".into(), "12:34".into()));
    }
}
