# Sources and test data

## Air pulsing in a smooth tube

L. Plotnikov and L. Osipov, *Applied Sciences* 14(17), 7758 (2024). Air at 22 ± 1 °C and 98.0 ± 0.2 kPa, circular tube with an internal diameter of 30 mm and a length of 1 m, smooth inner wall. A rotating flap pulses the flow. Figure 4, no turbulence inducer, frequency of 10.6 Hz and announced average velocity of 24.8 m/s. Section 2 distinguishes the measurement wires. The velocity wire is placed near the axis, while the local coefficient wire is positioned on a substrate abutting the inner surface. The measurement chain exhibits a response time of 3 to 6 ms. The announced relative uncertainties are 5.3% for local velocity and 10.9% for the local coefficient. The publication is open access under CC BY 4.0 and refers to its figures for data. [Article, DOI 10.3390/app14177758](https://doi.org/10.3390/app14177758) · [PDF consulted](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf)

The CSV files contain the reading coordinates, with the origin at the upper-left pixel of the extracted JPEG image. To visually verify the readings, use the PDF document and Poppler `pdfimages` in a working directory. The CSV for Figure 4 records the center points of lines, spaced every 5 ms from 10 to 290 ms, with a maximum horizontal shift of 2.5 ms to read the opaque areas of the dashed lines. Velocity is read from the same column. Figure 10 records only the center points of the symbols from the three series (7 per series). No adjustment is applied to the trend lines. No source files are modified or republished here.

```sh
pdfimages -f 6 -l 6 -j plotnikov.pdf figure4
pdfimages -f 9 -l 9 -j plotnikov.pdf figure10
sha256sum plotnikov.pdf figure4-000.jpg figure10-000.jpg
```

| File | SHA-256 |
|---|---|
| PDF | `79ee0685a86ae0a8e326afe28feb77b39ca4f1f07772198494b8ca2230486cf8` |
| JPEG Figure 4 | `698873f2ddb5d12f1f218c834a7c07156f20fb8efed4b26fe9e7ffb055a9652c` |
| JPEG figure 10 | `81b1714e14b2ccab9ba0b4e4f42720acf02f165294b6d11e86d623964f3b0152` |

## Nitrogen expansion, test 11

S. T. Munkejord et al., *Energy* 211, 118560 (2020). Section 2.2 and Table 2 identify the nitrogen probes. Sheet `Overview` and the workbook diagram specify that gas sensors advance 9 mm within an internal diameter of 40.8 mm. Sheet `Specifications`, lines 19 to 51, identifies wall probes in column G. Their radial depth and response are not documented. The individual workbook for test 11, under CC BY 4.0, is verified according to the GazFlow audit. [Experimenters' article](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf) · [Workbook and license](https://zenodo.org/records/3928227) · [Workbook audit](../../azote/README.md)

## Other expansions examined

- Tests 3, 4, 6, and 8 from the same SINTEF repository undergo phase change. Even test 3, initially gaseous, reaches a state where droplets appear. The initial gaseous portion is useful for studying wave speed but does not provide a second integral thermal trajectory for the current single-phase bench. [Munkejord et al., §4.2 and §5](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16)
- Test I1 by Haque and Richardson publishes gas pressure, internal wall temperature, and gas temperature. Nitrogen expands from a vertical tank, and natural convection produces stratification. The axial flow velocity law R21 is insufficient to define this flow. [Richardson et al., Figures 2 to 4](https://www.icheme.org/media/25273/major-hazards-onshore-and-offshore-icheme-symposium-series-130-1992-16-richardson.pdf)
- The decompression tests from Collard's thesis provide wall temperature histories for National Grid tests 3 and 4. These involve dense CO₂ undergoing phase change. Tests initially in gaseous state (1 and 2) are compared with respect to propagation speed as a function of pressure. [Collard, chapter 5](https://discovery.ucl.ac.uk/id/eprint/1471446/2/Alex%20Collard%20PhD%20Thesis%202015-08-03_FINAL_CORRECTED.pdf#page=109)
