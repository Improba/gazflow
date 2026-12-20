"""Generate the separate sensitivity variant, without changing the original."""
from pathlib import Path
import sys
a=Path(sys.argv[1]).read_text()
k='''    let eos = PseudoCritical::new(
        Pressure::from_pascals(4.6e6)?,
        Temperature::from_kelvin(190.)?,'''
if a.count(k)!=1:
    raise ValueError("unexpected source")
print(a.replace(k,'''    // Sutton A-5 and A-6, pressure psia to Pa and temperature Rankine to K.
    let g = gas["relative_density"].as_f64().ok_or("gas gravity")?;
    assert!((0.57..1.68).contains(&g) && g > 0.57);
    let pc = (756.8 - 131.0 * g - 3.6 * g * g) * 6894.757293168;
    let tc = (169.2 + 349.5 * g - 74.0 * g * g) / 1.8;
    let eos = PseudoCritical::new(
        Pressure::from_pascals(pc)?,
        Temperature::from_kelvin(tc)?,'''),end='')
