#[cfg(target_os = "linux")]
use std::io::Read;

use clap::{Parser, ValueEnum, builder::PossibleValue};

#[derive(Debug, Default, Clone, Parser)]
pub enum MemoryType {
	#[default]
	Main,
	Swap,
}

impl ValueEnum for MemoryType {
	fn value_variants<'a>() -> &'a [Self] {
		&[Self::Main, Self::Swap]
	}

	fn to_possible_value(&self) -> Option<PossibleValue> {
		match self {
			Self::Main => Some(PossibleValue::new("main")),
			Self::Swap => Some(PossibleValue::new("swap")),
		}
	}
}

#[derive(Debug, Default, Clone, Parser)]
pub enum MemoryStat {
	#[default]
	Free,
	Used,
	Total,
}

impl ValueEnum for MemoryStat {
	fn value_variants<'a>() -> &'a [Self] {
		&[Self::Free, Self::Used, Self::Total]
	}

	fn to_possible_value(&self) -> Option<PossibleValue> {
		match self {
			Self::Free => Some(PossibleValue::new("free")),
			Self::Used => Some(PossibleValue::new("used")),
			Self::Total => Some(PossibleValue::new("total")),
		}
	}
}

#[derive(Parser, Clone, Debug)]
pub enum Units {
	GB,
	MB,
	KB,
}

impl From<Units> for repr_size::Units {
	fn from(value: Units) -> Self {
		match value {
			Units::KB => Self::Kilobytes,
			Units::MB => Self::Megabytes,
			Units::GB => Self::Gigabytes,
		}
	}
}

impl ValueEnum for Units {
	fn to_possible_value(&self) -> Option<PossibleValue> {
		match self {
			Self::GB => Some(PossibleValue::new("gb")),
			Self::MB => Some(PossibleValue::new("mb")),
			Self::KB => Some(PossibleValue::new("kb")),
		}
	}

	fn value_variants<'a>() -> &'a [Self] {
		&[Self::GB, Self::KB, Self::MB]
	}
}

#[cfg(target_os = "linux")]
pub fn linux_mem_usage(
	stat: MemoryStat, memtype: MemoryType, include_swap: bool,
) -> Result<i64, Box<dyn std::error::Error>> {
	let mut result: i64 = 0;
	let mut f = std::fs::OpenOptions::new()
		.read(true)
		.open("/proc/meminfo")?;
	let mut s = String::new();
	f.read_to_string(&mut s)?;

	let (add, subtract) = match stat {
		MemoryStat::Free => {
			let v = match memtype {
				MemoryType::Main => {
					let mut v = vec!["MemAvailable"];
					if include_swap {
						v.append(&mut vec!["SwapFree"]);
					}
					v
				}
				MemoryType::Swap => vec!["SwapFree"],
			};

			(v, vec!["Active(anon)"])
		}
		MemoryStat::Used => match memtype {
			MemoryType::Main => {
				let mut sub = vec!["MemAvailable"];
				let mut add = vec!["MemTotal"];

				if include_swap {
					add.append(&mut vec!["SwapTotal"]);
					sub.append(&mut vec!["SwapFree"]);
				}

				(add, sub)
			}
			MemoryType::Swap => (vec!["SwapTotal"], vec!["SwapFree"]),
		},
		MemoryStat::Total => match memtype {
			MemoryType::Main => {
				// Active(anon) seems to get rid of the oversized discrepancy in MemTotal.
				// could be wrong about this, but it seems right?
				if include_swap {
					(vec!["MemTotal", "SwapTotal"], vec!["Active(anon)"])
				} else {
					(vec!["MemTotal"], vec!["Active(anon)"])
				}
			}
			MemoryType::Swap => (vec!["SwapTotal"], vec![]),
		},
	};

	for line in s.split('\n') {
		let parts: Vec<&str> = line.split(':').collect();
		if add.contains(&parts[0]) {
			let stats: Vec<&str> = parts[1].trim().split(' ').collect();
			result += stats[0].parse::<i64>().unwrap_or(0);
		} else if subtract.contains(&parts[0]) {
			let stats: Vec<&str> = parts[1].trim().split(' ').collect();
			result -= stats[0].parse::<i64>().unwrap_or(0);
		}
	}

	Ok(result * 1024)
}

#[cfg(target_os = "linux")]
fn linux_read_cpu_stat(remove_iowait: bool) -> Result<(f64, f64), Box<dyn std::error::Error>> {
	let mut f = std::fs::OpenOptions::new().read(true).open("/proc/stat")?;
	let mut s = String::new();
	f.read_to_string(&mut s)?;

	for line in s.split('\n') {
		let line: Vec<&str> = line.split_whitespace().collect();
		if line[0] == "cpu" {
			let total_used = line[1..line.len() - 2]
				.iter()
				.map(|x| x.parse::<f64>().unwrap_or(0.0))
				.reduce(|x, y| x + y)
				.unwrap_or(0.0);

			let idle: f64 = line[4].parse().unwrap_or(0.0);

			let mut active = total_used - idle;

			if remove_iowait {
				let iowait: f64 = line[5].parse().unwrap_or(0.0);
				active -= iowait;
			}

			return Ok((total_used, active));
		}
	}

	Ok((0.0, 0.0))
}

#[cfg(target_os = "linux")]
pub fn cpu_usage(seconds: f64, remove_iowait: bool) -> Result<f64, Box<dyn std::error::Error>> {
	let (total, active) = linux_read_cpu_stat(remove_iowait)?;

	std::thread::sleep(std::time::Duration::from_secs_f64(seconds));

	let (new_total, new_active) = linux_read_cpu_stat(remove_iowait)?;

	let delta_total = (new_total - total) / seconds;
	let delta_active = (new_active - active) / seconds;

	Ok((delta_active / delta_total) * 100.0)
}
