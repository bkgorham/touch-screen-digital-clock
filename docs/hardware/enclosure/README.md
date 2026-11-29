# Printable clock enclosure

Revision 5 is a two-piece enclosure for the original single Micro-B ESP32-2432S028R in landscape orientation. The front bezel is designed to sit flush with the touchscreen. The rear shell has a lower-right USB opening and a separate pocket with two screw standoffs for the AM2302/DHT22 breakout. The onboard photoresistor has a window in the front bezel.

| File | Purpose |
| --- | --- |
| [Combined slicer project](Touch%20Screen%20Digital%20Clock.3mf) | Bambu Studio project with both revision 5 enclosure halves and the LCD and DHT22 fit references |
| [Front bezel STL](clock-front.stl) | Screen and light-sensor openings, PCB mounting points, and closure posts |
| [Rear shell STL](clock-rear.stl) | USB cutout, board cavity, internal wire passage, matching closure pockets, and DHT22 vent and screw standoffs |
| [Development board STL](2.8inch_LCD_Model.stl) | Supplied ESP32 display board model for fit checks |
| [Editable Python model](enclosure.py) | Dimensions and mesh generation using the Python standard library |

## Check the fit

The PCB outline is **86 × 50 mm** with mounting holes **78 × 42 mm** apart, based on the manufacturer’s drawing. The LCD’s active area is **57.6 × 43.2 mm**. The bezel is sized for the measured **69 × 50 mm** glass, with 0.45 mm clearance per side for a **69.9 × 50.9 mm** opening. The glass offset, the **3.5 mm** glass-to-PCB spacing, and the connector clearance are still first-fit estimates. Compare these dimensions with your board before committing to both prints. [Manufacturer’s specification](../ESP32-2432S028R-datasheet.pdf) · [Mechanical drawing](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/OriginalDocumentation/3-Structure_Diagram/Dimensions.png)

Measure with the display facing you and the Micro-B socket on the lower right. The editable model measures X rightward and Y upward from the bottom-left PCB corner. Verify that the R21 photoresistor lines up with the front opening and your cable’s molded plug fits the side cutout. If the glass sits proud or recessed, correct the glass-to-PCB spacing in the source. The R21 opening is at the lower left. The sensor compartment was widened by 5 mm to fit the AM2302 breakout, making the outer footprint **122 × 62 mm**. The revision 4 bezel fits the revision 3 rear shell. [Board schematic](../ESP32-2432S028R-schematic.pdf)

The vent and screw positions come from the supplied AM2302 v1 STL, treated as millimeters. The PCB measures **38.8 × 22.32 mm** and its two mounting holes are **17.84 mm** apart. The sensor grille is **20.44 × 15.30 mm**. The rear opening adds **0.35 mm** clearance per edge, and the posts seat the PCB with the grille face **0.15 mm** behind the exterior surface. [DHT22 datasheet](../DHT22-datasheet.pdf)

### Board STL comparison

With the USB on the lower right, the supplied 2.8-inch LCD model puts the screw holes at about **3.11 and 82.88 mm** from the left PCB edge and **3.33 and 46.78 mm** from the lower edge. The enclosure uses the manufacturer’s nominal locations of **4 and 82 mm** horizontally and **4 and 46 mm** vertically. The supplied model differs by roughly **1.1–1.2 mm per hole**. The board photo appears closer to the manufacturer’s drawing. Check the actual board’s hole spacing before moving the posts.

The model’s R21 footprint lies within the current light window, with at least **1.4 mm** modeled edge clearance. Its LCD outline also differs slightly from the measured glass on your board. The model is **69.6 mm** wide and its right edge extends about **0.65 mm** past the current aperture. The bezel continues to use the measured **69 × 50 mm** glass size. Verify the real glass offset during dry-fit.

Edit the dimensions at the top of the source and regenerate both STLs from the repository root.

```sh
python3 docs/hardware/enclosure/enclosure.py
```

## Print and assemble

1. Open the combined 3MF in Bambu Studio, or import the current enclosure STLs in millimeters. The 3MF also contains LCD and DHT22 fit references. Select only the enclosure parts for printing. Both are oriented with the exterior face down. Start with 0.20 mm layers and three perimeters. Check slicer preview around the vents and the small cable passage.
2. Print the bezel first and dry-fit the board. The glass should pass freely through the opening and sit level with the face. The bezel should contact only the PCB supports. Check touch operation across the screen.
3. With USB power disconnected, mount the PCB to the bezel. The design has 2.0 mm square pilot holes for **M2.5 × 4 mm** plastic-threading screws. Test one screw gently for a snug fit and confirm the screw tip stays below the front face.
4. Insert the DHT22 breakout from the inside with its grille facing the rear opening. Seat the two PCB holes on the standoffs and secure them with **M2 × 4 mm** plastic-threading screws. The pilots are blind and have a shallow relief for the raised pads around the PCB holes. Route the wires through the internal divider notch to **CN1**. The bottom wall is closed. [Indoor sensor wiring](../../technical-reference.md#indoor-sensor)
5. Test-fit your USB plug and check that the photoresistor responds to light through the bezel. Then close the shell with **M2.5 × 16 mm** plastic-threading screws through the rear clearance holes into the bezel posts. The posts seat in matching pockets and provide about **3.2 mm** of thread engagement. Recheck touch, light readings, and indoor temperature with the enclosure closed.

## Revision history

| Revision | Changes | Verification |
| --- | --- | --- |
| 1 | Initial bezel and rear shell with Micro-B access, photoresistor opening, and ventilated DHT11 pocket | Both STLs passed connected-solid, mesh closure, and face-winding checks. Physical fit and thermal response are pending. |
| 2 | Moved the R21 window, relocated USB to the lower right, added bottom sensor harness clearance, and opened the vented pocket for a breakout board | Opening locations estimated from the supplied photo. Both parts passed mesh checks. Physical fit is pending. |
| 3 | Closed the bottom notch and fit the vent and two mounting posts to the supplied AM2302 breakout model | Both STLs passed mesh checks. Sensor vertices and triangle centers cleared the enclosure in a digital fit check. Physical fit is pending. |
| 4 | Enlarged the front opening for the measured 69 × 50 mm glass and preserved a wall beside the R21 window | Aperture, mounting post clearance, and mesh checked digitally. Physical fit is pending. |
| 5 | Added 4.8 mm wide, 1.6 mm tall closure posts and matching rear pockets for the four enclosure screws | Both STLs passed mesh checks. Screw engagement and pocket clearance checked digitally. Physical fit is pending. |
