# Training GasLib and fuel balance

## Shaft power

For a running training, the margin is the maximum power at its speed and ambient conditions, minus the sum of the shaft powers of the machines connected to this training. Machines sharing the same shaft rotate at a common speed. The calculation returns the signed margin in W. A negative value indicates an overload. [Humpola, §3.2, equations (3.37) to (3.39)](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

| Catalog type `.cs` | Abscissas of the maximum power polynomial | Form and result of the catalog |
| --- | --- | --- |
| `gasTurbine` | Speed `n` in tr/min and ambient temperature `T` in °C | Nine coefficients, with three terms in `n` per power of `T`. Result in kW. |
| `gasDrivenMotor` | Speed `n` in rpm | Three coefficients for `1, n, n²`. Result in kW. |
| `electricMotor` | Speed `n` in tr/min and, for the nine-term form, ambient temperature `T` in °C | The two previous forms are accepted. An incomplete nine-term series triggers an import error. |

For the nine-term form, `(a1 + a2·n + a3·n²) + (a4 + a5·n + a6·n²)·T + (a7 + a8·n + a9·n²)·T²` is evaluated. The code converts tr/s to tr/min and the caller's absolute temperature to °C at the time of curve evaluation. It then multiplies the result by 1,000 to deliver values in W. The schema declares coefficients under a generic XML type and specifies units for arguments and response in annotations. An ambient temperature is required for the nine-term form. A calibrated power curve is needed to obtain a margin. Measurement files remain available for verifying this curve. [Schema GasLib, CompressorStations.xsd](https://gaslib.zib.de/documentation.html)

## Energy input and gas withdrawal

For a gas drive, the polynomial `b1 + b2·P + b3·P²` takes the mechanical power `P` in kW and returns the chemical input power in kW. The mass flow rate of the fuel equals this power converted to W, divided by the mass-based heating value of the mixture at the inlet. The case provides the composition for ISO 6976 calculation, or a declared and traceable mass-based heating value in J/kg. The reference combustion temperature is not provided by the case: the code sets it to 0 °C (`CombustionTemperature::C0`) for the fuel heating value of a station (`law.rs`). The calculation distinguishes between shutdown, where consumption is zero, and idle operation, where the y-intercept of the polynomial may represent a retard consumption. The station law applies shutdown to any drive with zero shaft power, especially at zero flow: the maximum power curve is then not evaluated, avoiding the error of a piston compressor running at zero speed. [GasLib schema, driveType](https://gaslib.zib.de/documentation.html) · [Humpola, equation (3.39)](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

For an electric motor, the case must declare whether its consumption curve represents electrical input power or provide an efficiency in `]0, 1]`. With a declared efficiency, the electrical power equals the mechanical power divided by this efficiency. The fuel flow rate is zero. In all operating cases, the calculation rejects an input power below the requested mechanical power.

The suction intake gives `débit refoulé = débit entrant − débit combustible`. With a supply on a distinct node designated by `fuelGasVertex`, the mass of compressed gas is conserved between inlet and outlet, and the fuel is a withdrawal at this node. The balance applies each fuel flow only once after aggregation by drive. [GasLib schema, Gas.xsd](https://gaslib.zib.de/documentation.html) · [Humpola, §3.2](https://edocs.tib.eu/files/e01dh14/791337804.pdf#page=59)

## Control points

| Public interface and drive | Published point | Published value | Polynomial value |
| --- | --- | ---: | ---: |
| GasLib-4197, `compressorStation_8/drive_1`, turbine | 4 778 tr/min, −5 °C | 11 260 kW at the shaft | 11 260.222 kW |
| Same turbine | 6 825 tr/min, 25 °C | 10 325 kW at the shaft | 10 324.859 kW |
| Same turbine | 10 500 kW at the shaft | 46 215 kW of fuel | 46 215 kW |
| GasLib-582, `compressorStation_5/drive_2`, gas engine | 250 tr/min | 6 600 kW at the shaft | 6 600 kW |
| Same engine | 7 000 kW at the shaft | 20 621 kW of fuel | 20 621 kW |

For the sixteen maximum power measurements of the GasLib-4197 turbine, the maximum absolute fitting error is 0.865 kW. The point at −5 °C also distinguishes unit and coefficient ordering conventions. For the legacy `P_CS2_M4` drive in GasLib-11, the published coefficients give 25 000 kW of fuel input at 8 000 kW of mechanical power and 5 000 kW at idle. This file contains no corresponding measurements. The GasLib-11, 24, 40, 135, 582 and 4197 catalogs reviewed contain 73 turbines and one gas engine. Synthetic tests check both electric motor formulations and the motor balance. [GasLib test sets](https://gaslib.zib.de/testData.html) · [GasLib archives](https://gaslib.zib.de/data.html)

GasLib Station Data, CC BY 3.0. [GasLib-4197-v1-20211129.cs](https://gaslib.zib.de/download/data/GasLib-4197-v1-20211129.cs) · [GasLib-582-v2-20211129.cs](https://gaslib.zib.de/download/data/GasLib-582-v2-20211129.cs) · [Pfetsch et al., ZIB-Report 12-41](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf)
