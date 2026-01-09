use clap::{Parser, Subcommand};
use statpick::{MemoryStat, MemoryType, Units};

#[derive(Parser, Debug, Clone)]
#[command(version, about)]
struct MainArgs {
	#[command(subcommand)]
	commands: Commands,
}

#[derive(Subcommand, Clone, Debug)]
enum Commands {
	#[cfg(target_os = "linux")]
	#[command(about = "CPU usage metrics")]
	CPU(CPUArgs),
	#[command(name = "mem", about = "Memory usage metrics")]
	Memory(MemoryArgs),
}

#[cfg(target_os = "linux")]
#[derive(Parser, Clone, Debug)]
struct CPUArgs {
	#[arg(
		short,
		long,
		help = "How long to wait for usage data, in seconds (as decimal); compute the average over a second",
		long_help = "Wait for this amount of time in seconds (decimal allowed) and use it to determine the average per-second usage over that period of time. Set higher for more accuracy, lower for a quicker response time.",
		default_value = "0.01"
	)]
	wait: f64,

	#[arg(
		short,
		long,
		help = "Remove iowait from the sampled data",
		long_help = "By default, iowait is included in the summation; only idle is not. This can lead to misleading results about actual CPU usage, as the iowait can exaggerate it."
	)]
	remove_iowait: bool,

	#[arg(
		short,
		long,
		help = "Do not add a percent symbol; do not format the number at all",
		default_value = "false"
	)]
	full_values: bool,
}

#[derive(Parser, Clone, Debug)]
struct MemoryArgs {
	#[arg(
		short,
		long,
		help = "Do not try to convert the value to human units",
		long_help = "This will print a basic integer, signed 64-bit in size, that represents the number requested. If off, it will try to simplify with a human unit that fits the size.",
		default_value = "false"
	)]
	full_values: bool,

	#[arg(
		short,
		long,
		help = "Require this unit be used when converting numbers to human form; only if --full-values is false",
		long_help = "This will force the unit conversion routines to fixate on a specific unit of measurement; values that are not at least one of the current unit will yield a 0 for the output"
	)]
	units: Option<Units>,

	#[arg(
		short,
		long,
		help = "Include swap in any yielded values (ignored for swap memory type)"
	)]
	include_swap: bool,

	#[arg(
		short,
		long,
		help = "Change memory type; `swap` does not respect --include-swap",
		default_value = "main"
	)]
	memory_type: MemoryType,

	#[arg(default_value = "free")]
	stat: MemoryStat,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let args = MainArgs::parse();
	match args.commands {
		Commands::CPU(args) => {
			let usage = statpick::cpu_usage(args.wait, args.remove_iowait)?;
			if args.full_values {
				println!("{}", usage);
			} else {
				println!("{:.2}%", usage);
			}
		}
		Commands::Memory(args) => {
			let value = if cfg!(target_os = "linux") {
				statpick::linux_mem_usage(args.stat, args.memory_type, args.include_swap)?
			} else {
				rustix::system::sysinfo().freeram.try_into()?
			};

			if args.full_values {
				println!("{}", value);
			} else {
				let positive = value >= 0;
				// hilarious fucking bug
				let value =
					repr_size::Size::from(usize::try_from(if positive { value } else { -value })?);
				let repr = if let Some(unit) = args.units {
					value.repr(unit.into())
				} else {
					value.to_string()
				};

				println!("{}{}", if positive { "" } else { "-" }, repr);
			}
		}
	}

	Ok(())
}
