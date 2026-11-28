# Printable clock enclosure

Revision 3 is a two-piece enclosure for the original single Micro-B ESP32-2432S028R in landscape orientation. The front bezel is designed to sit flush with the touchscreen. The rear shell has a lower-right USB opening and a separate pocket with two screw standoffs for the AM2302/DHT22 breakout. The onboard photoresistor has a window in the front bezel.

| File | Purpose |
| --- | --- |
| [Front bezel STL](clock-front.stl) | Screen and light-sensor openings and PCB mounting points |
| [Rear shell STL](clock-rear.stl) | USB cutout, board cavity, internal wire passage, and DHT22 vent and screw standoffs |
| [Editable Python model](enclosure.py) | Dimensions and mesh generation using the Python standard library |

## Check the fit

The PCB outline is **86 × 50 mm** with mounting holes **78 × 42 mm** apart, based on the manufacturer’s drawing. The LCD’s active area is **57.6 × 43.2 mm**. The bezel uses a nominal 60 × 44 mm glass outline plus 0.45 mm clearance per side. The glass outline, its offset, the **3.5 mm** glass-to-PCB spacing, and the connector clearance are first-fit assumptions. Compare these dimensions with your board before committing to both prints. [Manufacturer’s specification](../ESP32-2432S028R-datasheet.pdf) · [Mechanical drawing](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/OriginalDocumentation/3-Structure_Diagram/Dimensions.png)

Measure with the display facing you and the Micro-B socket on the lower right. The editable model measures X rightward and Y upward from the bottom-left PCB corner. Verify that the R21 photoresistor lines up with the front opening and your cable’s molded plug fits the side cutout. If the glass sits proud or recessed, correct the glass-to-PCB spacing in the source. The R21 opening is at the lower left. The sensor compartment was widened by 5 mm to fit the AM2302 breakout, making the outer footprint **122 × 62 mm**. Print both revision 3 halves so their edges match. [Board schematic](../ESP32-2432S028R-schematic.pdf)

The vent and screw positions come from the supplied AM2302 v1 STL, treated as millimeters. The PCB measures **38.8 × 22.32 mm** and its two mounting holes are **17.84 mm** apart. The sensor grille is **20.44 × 15.30 mm**. The rear opening adds **0.35 mm** clearance per edge, and the posts seat the PCB with the grille face **0.15 mm** behind the exterior surface. [DHT22 datasheet](../DHT22-datasheet.pdf)

Edit the dimensions at the top of the source and regenerate both STLs from the repository root.

```sh
python3 docs/hardware/enclosure/enclosure.py
```

## Print and assemble

1. Import the two STLs in millimeters. Both are oriented with the exterior face down. Start with 0.20 mm layers and three perimeters. Check slicer preview around the vents and the small cable passage.
2. Print the bezel first and dry-fit the board. The glass should pass freely through the opening and sit level with the face. The bezel should contact only the PCB supports. Check touch operation across the screen.
3. With USB power disconnected, mount the PCB to the bezel. The design has 2.0 mm square pilot holes for **M2.5 × 4 mm** plastic-threading screws. Test one screw gently for a snug fit and confirm the screw tip stays below the front face.
4. Insert the DHT22 breakout from the inside with its grille facing the rear opening. Seat the two PCB holes on the standoffs and secure them with **M2 × 4 mm** plastic-threading screws. The pilots are blind and have a shallow relief for the raised pads around the PCB holes. Route the wires through the internal divider notch to **CN1**. The bottom wall is closed. [Indoor sensor wiring](../../technical-reference.md#indoor-sensor)
5. Test-fit your USB plug and check that the photoresistor responds to light through the bezel. Then close the shell with **M2.5 × 16 mm** plastic-threading screws through the rear clearance holes. Recheck touch, light readings, and indoor temperature with the enclosure closed.

## Revision history

| Revision | Changes | Verification |
| --- | --- | --- |
| 1 | Initial bezel and rear shell with Micro-B access, photoresistor opening, and ventilated DHT11 pocket | Both STLs passed connected-solid, mesh closure, and face-winding checks. Physical fit and thermal response are pending. |
| 2 | Moved the R21 window, relocated USB to the lower right, added bottom sensor harness clearance, and opened the vented pocket for a breakout board | Opening locations estimated from the supplied photo. Both parts passed mesh checks. Physical fit is pending. |
| 3 | Closed the bottom notch and fit the vent and two mounting posts to the supplied AM2302 breakout model | Both STLs passed mesh checks. Sensor vertices and triangle centers cleared the enclosure in a digital fit check. Physical fit is pending. |
