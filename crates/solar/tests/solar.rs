use solar_positioning::time::JulianDate;
use solar_positioning::{Location, SolarPositions};
use sunroom_solar::*;

// Day of year, 2026.
const MAR_20: u32 = 79;
const JUN_1: u32 = 152;
const JUN_21: u32 = 172;
const DEC_1: u32 = 335;
const DEC_21: u32 = 355;

fn noon_elevation(lat: f64, day: u32) -> f64 {
    let noon = day_events(lat, 0.0, 2026, day, 0.0).solar_noon_min;
    sun_position(lat, 0.0, 2026, day, noon, 0.0).elevation_deg
}

#[test]
fn equinox_and_solstice_noon() {
    assert_eq!(month_day(2026, MAR_20), (3, 20));
    assert_eq!(month_day(2026, JUN_21), (6, 21));
    assert_eq!(month_day(2026, DEC_21), (12, 21));
    for lat in [0.0_f64, 30.0, 46.0, 60.0, -35.0] {
        let el = noon_elevation(lat, MAR_20);
        assert!((el - (90.0 - lat.abs())).abs() < 0.4, "lat {lat}: {el}");
    }
    let june = noon_elevation(46.0, JUN_21);
    assert!((june - (90.0 - 46.0 + 23.44)).abs() < 0.3, "{june}");
    let december = noon_elevation(46.0, DEC_21);
    assert!((december - (90.0 - 46.0 - 23.44)).abs() < 0.3, "{december}");
}

#[test]
fn matches_spa() {
    // (latitude, longitude, UTC offset)
    let places = [
        (51.5074, -0.1278, 0.0),
        (-33.8688, 151.2093, 10.0),
        (-0.1807, -78.4678, -5.0),
        (64.1466, -21.9426, 0.0),
        (35.6762, 139.6503, 9.0),
    ];
    // (month, day, day of year, minutes from solar noon)
    let instants = [
        (1, 15, 15, -100.0),
        (2, 20, 51, 90.0),
        (3, 20, MAR_20, -240.0),
        (5, 5, 125, 300.0),
        (6, 21, JUN_21, -330.0),
        (8, 10, 222, 200.0),
        (10, 1, 274, -150.0),
        (11, 25, 329, 100.0),
    ];
    let spa = SolarPositions::new();
    let (mut max_el, mut max_az) = (0.0_f64, 0.0_f64);
    for (lat, lon, offset) in places {
        let mut checked = 0;
        for (month, day, doy, from_noon) in instants {
            let minutes = day_events(lat, lon, 2026, doy, offset).solar_noon_min + from_noon;
            let ours = sun_position(lat, lon, 2026, doy, minutes, offset);
            if ours.elevation_deg <= 0.0 {
                continue;
            }
            let midnight = JulianDate::from_utc(2026, month, day, 0, 0, 0.0, 69.0).unwrap();
            let jd = midnight.julian_date() + (minutes - 60.0 * offset) / 1440.0;
            let location = Location {
                latitude: lat,
                longitude: lon,
            };
            let theirs = spa
                .at_from_julian(JulianDate::new(jd, 69.0).unwrap(), location, 0.0, None)
                .unwrap();
            let el = (ours.elevation_deg - theirs.elevation_angle()).abs();
            let az = ((ours.azimuth_deg - theirs.azimuth() + 540.0) % 360.0 - 180.0).abs();
            assert!(el < 0.1, "{lat},{lon} {month}-{day}: elevation off {el}");
            assert!(az < 0.2, "{lat},{lon} {month}-{day}: azimuth off {az}");
            max_el = max_el.max(el);
            max_az = max_az.max(az);
            checked += 1;
        }
        assert!(checked >= 6, "{lat},{lon}: only {checked} instants above horizon");
    }
    println!("max error vs SPA: elevation {max_el:.4}, azimuth {max_az:.4}");
}

#[test]
fn published_sunrise_sunset() {
    // (latitude, longitude, UTC offset, day, sunrise, sunset)
    let cases = [
        (40.7128, -74.0060, -4.0, JUN_1, (5, 27), (20, 21)),
        (51.5074, -0.1278, 0.0, DEC_1, (7, 43), (15, 54)),
        (-33.8688, 151.2093, 11.0, DEC_1, (5, 37), (19, 50)),
        (1.3521, 103.8198, 8.0, JUN_1, (6, 56), (19, 8)),
    ];
    let minutes = |(h, m): (u32, u32)| f64::from(h * 60 + m);
    for (lat, lon, offset, day, rise, set) in cases {
        let events = day_events(lat, lon, 2026, day, offset);
        let (got_rise, got_set) = (events.sunrise_min.unwrap(), events.sunset_min.unwrap());
        println!("{lat},{lon}: rise {got_rise:.1} set {got_set:.1}");
        assert!((got_rise - minutes(rise)).abs() <= 3.0, "{lat}: rise {got_rise}");
        assert!((got_set - minutes(set)).abs() <= 3.0, "{lat}: set {got_set}");
    }
}

#[test]
fn sanity() {
    for (az, el) in [(0.0, 0.0), (90.0, 45.0), (200.0, -30.0), (359.5, 80.0)] {
        let (a, e) = azimuth_elevation(direction(az, el));
        assert!((a - az).abs() < 1e-9 && (e - el).abs() < 1e-9, "{az},{el}: {a},{e}");
    }
    let london = |minutes| sun_position(51.5074, -0.1278, 2026, JUN_21, minutes, 0.0);
    let (morning, afternoon) = (london(8.0 * 60.0), london(16.0 * 60.0));
    assert!(morning.azimuth_deg > 45.0 && morning.azimuth_deg < 135.0);
    assert!(afternoon.azimuth_deg > 225.0 && afternoon.azimuth_deg < 315.0);

    let samples = year_samples(51.5074, -0.1278, 2026, 0.0, 60.0);
    let hours: f64 = samples.iter().map(|s| f64::from(s.hours)).sum();
    assert!((4300.0..=4600.0).contains(&hours), "{hours}");

    let kind = |day| day_events(80.0, 0.0, 2026, day, 0.0).kind;
    assert_eq!(kind(JUN_21), DayKind::PolarDay);
    assert_eq!(kind(DEC_21), DayKind::PolarNight);
}
