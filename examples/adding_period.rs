use finql::time_period::TimePeriod;
use time::UtcDateTime;

fn main() {
    let today = UtcDateTime::now().date();
    let quarterly = "3M".parse::<TimePeriod>().unwrap();
    let date_in_three_months = today + quarterly;
    println!(
        "The date a quarter year after {} is the date {}.",
        today, date_in_three_months
    );
    println!(
        "The date has been calculated by adding the period {} to the original date.",
        quarterly
    );

    println!("Try it yourself, enter an arbitrary time period:");
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();
    let input = input.trim();
    let period = input.parse::<TimePeriod>().unwrap();
    let future_date = today + period;
    println!("Today plus a time period of {} is {}.", period, future_date);
}
