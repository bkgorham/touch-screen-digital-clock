# Printable clock enclosure

Revision 13 updates the front bezel of the two-piece enclosure for the original single Micro-B ESP32-2432S028R in landscape orientation. The front bezel recesses the touchscreen and covers its glass edges with a beveled lip. Both rear shells have a lower-right USB opening, a separate vented sensor compartment, and a rear-facing speaker grille. Choose the rear shell for your sensor board. The onboard photoresistor has a window in the front bezel.

| File | Purpose |
| --- | --- |
| [Combined slicer project](Touch%20Screen%20Digital%20Clock.3mf) | Revision 12 Bambu Studio project with the front, both rear variants, and the LCD and sensor fit references. |
| [Front bezel STL](clock-front.stl) | Screen and light-sensor openings, PCB mounting points, and closure posts |
| [DHT22 rear shell STL](clock-rear.stl) | Deeper rear with speaker grille, DHT22 vent and screw standoffs, and internal wire passage |
| [DHT11 rear shell STL](clock-rear-dht11.stl) | Deeper rear with speaker grille, DHT11 vent, two PCB edge clamps, and an internal wire passage |
| [Development board STL](2.8inch_LCD_Model.stl) | Supplied ESP32 display board model for fit checks |
| [DHT11 reference STL](DHT11.stl) | Supplied sensor mesh used to size the DHT11 rear shell. |
| [Editable Python model](enclosure.py) | Dimensions and mesh generation using the Python standard library |

## Print and assemble

Use the revision 13 front with either revision 12 rear. The assembled case measures **122 × 65.2 × 25 mm**.

| Location | Fasteners |
| --- | --- |
| LCD PCB to front bezel | Four M2.5 × 4 mm plastic-threading screws |
| Front bezel to rear | Six M2.5 × 14 mm pan-head plastic-threading screws |
| DHT22 PCB | Two M2 × 4 mm plastic-threading screws |
| DHT11 PCB edge clamps | Two M2 × 4 mm pan-head plastic-threading screws with heads about 3.8 mm wide |

1. Open the combined 3MF in Bambu Studio, or import the front and your chosen rear STL in millimeters. The 3MF contains the revision 12 front. Delete that front and import the revision 13 front STL before slicing. The 3MF also contains the LCD, DHT11, and DHT22 fit references. Select the front and only the rear variant for your sensor. Both export with the exterior face down and the Y mirror already applied. If you reuse an older Bambu Studio plate, delete its enclosure objects and import the new STLs directly so the old mirror transform is cleared. Start with 0.20 mm layers and three perimeters. Check slicer preview around the vents and the small cable passage.
2. Print the bezel first and dry-fit the board. Insert the glass into the front bezel from behind. It should seat in the pocket without touching the lip. Check that the lip clears the active display area, and test touch response at the edges. After seating the PCB, check the USB plug and both buttons again with the rear fitted.
3. With USB power disconnected, mount the PCB to the bezel. The design has 2.0 mm square pilot holes for **M2.5 × 4 mm** plastic-threading screws. Test one screw gently for a snug fit and confirm the screw tip stays below the front face.
4. Mount the sensor from inside with its grille facing the rear opening and the wiring end down. For the **DHT22**, seat the PCB holes on the standoffs and use two **M2 × 4 mm** plastic-threading screws. For the **DHT11**, place the PCB on the two ledges and use two **M2 × 4 mm pan-head plastic-threading screws** with heads about **3.8 mm** wide. Tighten just enough for each head to hold the PCB against its ledge. Route the wires through the internal divider notch to **CN1**. The bottom wall is closed. [Indoor sensor wiring](../../technical-reference.md#indoor-sensor)
5. Mount the speaker inside the rear cover with its sound face toward the grille. Secure the speaker by its frame with thin double-sided mounting tape kept away from the cone and slots. Bring the leads out through the open end of the cradle, plug into **SPK / P4**, and tuck excess wire clear of BOOT, RESET, and the closure posts. [Speaker wiring](../../technical-reference.md#speaker)
6. Test-fit your USB plug with the PCB on the taller standoffs and check that the photoresistor responds to light through the bezel. Route the harness clear of the closure posts. Close the shell with **six M2.5 × 14 mm** pan-head plastic-threading screws through the rear clearance holes into the bezel posts. The posts sit in matching pockets and provide about **3.2 mm** of thread engagement. Tighten the screws gradually on alternating sides so the seam closes evenly. Before fully tightening, verify that neither button is held down and that the speaker leads are clear of the seam. Recheck touch, light readings, and indoor temperature with the enclosure closed.

Each long wall is **4 mm** thick, with **1.7 mm** of material between the screw pocket and the outside wall at its thinnest point. Each long edge has one fastener at the temperature sensor compartment and two at the LCD compartment. The lower middle fastener is offset from the sensor harness route.

## Check the fit

The PCB outline is **86 × 50 mm** with mounting holes **78 × 42 mm** apart, based on the manufacturer’s drawing. The LCD’s active area is **57.6 × 43.2 mm**. The rear glass pocket is **69.9 × 50.9 mm** for the measured **69 × 50 mm** glass. At the front face the lip overlaps the previous opening by **7 mm** on the right (opposite the light sensor) and **2.5 mm** on the other three sides. The exterior opening is **60.4 × 45.9 mm** and narrows to **59.1 × 44.6 mm** below the **0.65 mm × 45°** bevel. The **1.6 mm** lip sits over the glass, whose touch surface is nominally **3.0 mm** behind the front face. The revision 13 PCB seats are **6.5 mm** behind the front face, adding **1 mm** of clearance at the lip. The glass offset, **3.5 mm** glass-to-PCB spacing, and connector clearance are estimates. Compare these dimensions with your board before committing to both prints. [Manufacturer’s specification](../ESP32-2432S028R-datasheet.pdf) · [Mechanical drawing](https://github.com/witnessmenow/ESP32-Cheap-Yellow-Display/blob/main/OriginalDocumentation/3-Structure_Diagram/Dimensions.png)

Measure with the display facing you and the Micro-B socket on the lower right. The editable model measures X rightward and Y upward from the bottom-left PCB corner. Verify that the R21 photoresistor lines up with the front opening and your cable’s molded plug fits the side cutout. If the glass sits proud or recessed, correct the glass-to-PCB spacing in the source. The R21 opening is at the lower left. [Board schematic](../ESP32-2432S028R-schematic.pdf)

The vent and screw positions come from the supplied AM2302 v1 STL, treated as millimeters. The PCB measures **38.8 × 22.32 mm** and its two mounting holes are **17.84 mm** apart. The sensor grille is **20.44 × 15.30 mm**. The rear opening adds **0.35 mm** clearance per edge, and the posts seat the PCB with the grille face **0.15 mm** behind the exterior surface. [DHT22 datasheet](../DHT22-datasheet.pdf)

The DHT22 vent and mounting posts moved **4.5 mm upward**. The PCB ends about **1.2 mm** below the nearest edge of the upper closure pocket, leaving more room for its wire harness below.

The DHT11 version fits the supplied **16 × 19 mm** PCB outline and keeps the pin end down. The grille is recessed **1.85 mm** from the rear surface to clear the connector behind it. Two offset posts locate the board by its long edges. The screw shafts sit next to the PCB, and the pan heads overlap the board by about **0.85 mm** with 3.8 mm heads. Support ledges carry the clamping load.

### Speaker and button clearance

Both shells extend **8 mm** farther behind the LCD board, where the rear wall could contact BOOT and RESET. The **25.8 × 14.8 mm** cradle is designed around a nominal **25 × 14 mm** Jessinie 2514 speaker. Use a speaker body up to **6 mm** thick with a thin mounting pad. Check these dimensions on the actual speaker before printing. Five narrow slots protect the speaker face behind the **2.2 mm** rear wall. The cradle is open at the wire end, with a path through the LCD compartment to the board's **SPK / P4** connector.

### Board STL comparison

With the USB on the lower right, the supplied 2.8-inch LCD model puts the screw holes at about **3.11 and 82.88 mm** from the left PCB edge and **3.33 and 46.78 mm** from the lower edge. The enclosure places the light-sensor-side posts at **3 mm** from the left PCB datum and the opposite posts at **82 mm**. Both pairs are at **4 and 46 mm** vertically. The board photo appears closer to the manufacturer’s drawing. Check the actual board’s hole spacing before moving the posts.

The model’s R21 footprint lies within the current light window, with at least **1.4 mm** modeled edge clearance. Its LCD outline also differs slightly from the measured glass on your board. The model is **69.6 mm** wide and its right edge extends about **0.65 mm** past the current aperture. The bezel continues to use the measured **69 × 50 mm** glass size. Verify the real glass offset during dry-fit.

## Regenerate the meshes

Edit the dimensions at the top of the source and regenerate the front and both rear STLs from the repository root.

```sh
python3 docs/hardware/enclosure/enclosure.py
```

## Revision history

| Revision | Changes | Verification |
| --- | --- | --- |
| 1 | Initial bezel and rear shell with Micro-B access, photoresistor opening, and ventilated DHT11 pocket | Both STLs passed connected-solid, mesh closure, and face-winding checks. Physical fit and thermal response are pending. |
| 2 | Moved the R21 window, relocated USB to the lower right, added bottom sensor harness clearance, and opened the vented pocket for a breakout board | Opening locations estimated from the supplied photo. Both parts passed mesh checks. Physical fit is pending. |
| 3 | Closed the bottom notch and fit the vent and two mounting posts to the supplied AM2302 breakout model | Both STLs passed mesh checks. Sensor vertices and triangle centers cleared the enclosure in a digital fit check. Physical fit is pending. |
| 4 | Enlarged the front opening for the measured 69 × 50 mm glass and preserved a wall beside the R21 window | Aperture, mounting post clearance, and mesh checked digitally. Physical fit is pending. |
| 5 | Added 4.8 mm wide, 1.6 mm tall closure posts and matching rear pockets for the four enclosure screws | Both STLs passed mesh checks. Screw engagement and pocket clearance checked digitally. Physical fit is pending. |
| 6 | Recessed the touchscreen 2 mm with taller PCB standoffs and an asymmetric beveled lip | Front STL passed mesh checks. The rear STL is shared with revision 5. Check the active display area, touch at the edges, and USB plug clearance on the printed assembly. |
| 7 | Thickened the long walls and moved to six taller, offset closure posts for 12 mm screws | Both STLs passed mesh checks. Screw engagement, pocket wall thickness, and PCB edge clearance checked digitally. Physical harness clearance and seam closure are pending. |
| 8 | Redistributed the six closure fasteners so the temperature compartment has two and the LCD compartment has four | Both meshes passed digital checks. Physical harness clearance and seam closure are pending. |
| 9 | Raised the DHT22 mount and added a DHT11 rear with edge-clamping screw posts | Both rear meshes passed manifold checks. Sampled sensor STL vertices and triangle centers cleared the modeled shells. Printed fit is pending. |
| 10 | Shifted both LCD mounting posts on the photoresistor side 2 mm outward | The front STL passed mesh checks. Physical fit is pending. |
| 11 | Deepened both rear shells by 8 mm and added the 2514 speaker grille, cradle, and wire exit | Both rear STLs passed mesh checks. Button clearance, speaker fit, and harness routing need a printed fit check. |
| 12 | Extended the front closure posts and rear pockets by 6 mm for 14 mm screws. Shifted the light-sensor-side LCD posts 1 mm inward. | All STLs passed mesh checks. Nominal screw engagement and modeled sensor clearance verified. Printed fit is pending. |
| 13 | Raised all four LCD PCB standoffs by 1 mm to relieve pressure on the touchscreen lip | Updated front passed mesh checks. The model adds 1 mm of clearance at the lip. Printed fit is pending. |
