#!/usr/bin/env python3
"""Generate the clock enclosure's two binary STLs (millimeters)."""
from collections import Counter
from itertools import product
from math import hypot
from pathlib import Path
from struct import pack

# Board coordinates viewed from the front, with the Micro-B port at the lower right.
BOARD_W, BOARD_H = 86.0, 50.0
HOLE_INSET = 4.0
LDR_SIDE_POST_X = 3.0  # Light-sensor-side LCD post centers from the left PCB datum.
GLASS_X, GLASS_Y = 8.0, 0.0  # Offset estimated from the board photo.
GLASS_W, GLASS_H = 69.0, 50.0
GLASS_CLEARANCE = 0.45  # Per side.
GLASS_TO_PCB = 3.5    # Distance from the touch surface to the PCB front.
GLASS_RECESS, LIP_THICKNESS, LIP_BEVEL = 3.0, 1.6, 0.65
GLASS_POCKET = (
    GLASS_X - GLASS_CLEARANCE, GLASS_X + GLASS_W + GLASS_CLEARANCE,
    GLASS_Y - GLASS_CLEARANCE, GLASS_Y + GLASS_H + GLASS_CLEARANCE,
)
# Overlap measured at the exterior face from the previous opening edges.
LIP_EDGES = (2.5, 7.0, 2.5, 2.5)
LDR_X0, LDR_X1, LDR_Y0, LDR_Y1 = 0.5, 6.3, 7.5, 15.0
USB_CENTER_Y, USB_WIDTH, USB_REAR_Z = 13.5, 19.0, 14.0
FACE, DEPTH = 2.6, 25.0
X0, X1, Y0, Y1 = -31.0, 91.0, -7.6, 57.6
LONG_WALL = 4.0  # Extra material outside the screw pockets, preserving the inner cavity.
BACK_WALL = 2.2

# AM2302 v1.stl axes map to case Y (length), Z (depth), X (width).
DHT_X, DHT_Y = -27.5, 10.5
DHT_HOLE_CENTERS = ((2.33, 2.54), (20.17, 2.54))
DHT_FACE_BOUNDS = (3.51, 18.81, 11.62, 32.06)
DHT_VENT_CLEARANCE = 0.35  # Each side.
DHT_FACE_TO_PCB = 8.28 - 1.65
DHT_FACE_RECESS = 0.15
DHT_POST_WIDTH, DHT_POST_PILOT = 4.6, 1.7
# DHT11.stl maps to case (x + origin_x, top_y - z, y + origin_z).
DHT11_X, DHT11_TOP = -24.3, 49.3
DHT11_Z = DEPTH - 10.35  # Keep the grille recessed 1.85 mm at any shell depth.
DHT11_PCB_WIDTH = 16.0
DHT11_PCB_BACK, DHT11_PCB_FRONT = 1.75, 3.0
DHT11_CLAMP_AXIS_OFFSET = 1.05  # Nominal M2 shank leaves 0.05 mm at the edge.
# Speaker envelope is nominal 25 x 14 mm plus 0.4 mm clearance per edge.
SPEAKER_X, SPEAKER_Y = 46.0, 25.0
SPEAKER_POCKET_LENGTH, SPEAKER_POCKET_WIDTH = 25.8, 14.8
SPEAKER_RAIL_HEIGHT, SPEAKER_RAIL_WIDTH = 2.0, 1.4
CASE_POST_WIDTH, CASE_POST_HEIGHT = 4.8, 11.6
CASE_PILOT_FLOOR = 10.5  # Leaves 0.5 mm below a 14 mm screw seated at the rear face.
CASE_POCKET_CLEARANCE, CASE_POCKET_DEPTH_CLEARANCE = 0.3, 0.15
# Each long edge has one post at the sensor bay and two at the LCD bay.
# Stagger the lower LCD post away from the indoor sensor harness route.
CASE_SCREWS = (
    (-17.5, -3.2), (16.0, -3.2), (80.0, -3.2),
    (-17.5, 53.2), (23.0, 53.2), (80.0, 53.2),
)


def box(x0, x1, y0, y1, z0, z1):
    bounds = tuple(round(value, 4) for value in (x0, x1, y0, y1, z0, z1))
    assert all(bounds[i] < bounds[i + 1] for i in (0, 2, 4)), bounds
    return bounds


def centered(x, y, width, z0, z1):
    half = width / 2
    return box(x - half, x + half, y - half, y + half, z0, z1)


def front():
    solid = [box(X0, X1, Y0, Y1, 0, FACE)]
    x0, x1, y0, y1 = GLASS_POCKET
    left, right, bottom, top = LIP_EDGES
    cuts = [
        box(*GLASS_POCKET, LIP_THICKNESS, FACE + 1),
        box(x0 + left + LIP_BEVEL, x1 - right - LIP_BEVEL,
            y0 + bottom + LIP_BEVEL, y1 - top - LIP_BEVEL, -1, FACE + 1),
        box(LDR_X0, LDR_X1, LDR_Y0, LDR_Y1, -1, FACE + 1),
    ]
    pcb_seat = GLASS_TO_PCB + GLASS_RECESS
    for x, y in product((LDR_SIDE_POST_X, BOARD_W - HOLE_INSET), (HOLE_INSET, BOARD_H - HOLE_INSET)):
        solid.append(centered(x, y, 5.6, FACE - 0.2, pcb_seat))
        cuts.append(centered(x, y, 2.0, 0.65, pcb_seat + 1))
    for x, y in CASE_SCREWS:
        solid.append(centered(x, y, CASE_POST_WIDTH, FACE - 0.2, FACE + CASE_POST_HEIGHT))
        cuts.append(centered(x, y, 2.0, CASE_PILOT_FLOOR, FACE + CASE_POST_HEIGHT + 1))
    return solid, cuts


def rear(*, dht11=False):
    solid = [box(X0, X1, Y0, Y1, FACE, DEPTH)]
    inside = DEPTH - BACK_WALL
    wire_y = (18.0, 28.0) if dht11 else (-0.5, 9.5)
    cuts = [
        box(-1.5, X1 - 2.4, Y0 + LONG_WALL, Y1 - LONG_WALL, FACE - 1, inside),
        box(X0 + 2.4, -4.0, Y0 + LONG_WALL, Y1 - LONG_WALL, FACE - 1, inside),
        # The USB opening extends to the assembly seam.
        box(85, X1 + 1, USB_CENTER_Y - USB_WIDTH / 2, USB_CENTER_Y + USB_WIDTH / 2,
            FACE - 1, USB_REAR_Z),
        # Keep the wire passage internal, near the breakout connector.
        box(-4.7, -0.8, *wire_y, FACE - 1, inside - 1.6),
    ]
    vent, posts = dht11_mount(inside) if dht11 else dht22_mount(inside)
    cuts.append(vent)
    grille, rails = speaker_mount(inside)
    cuts.extend(grille)
    posts.extend(rails)
    for x, y in CASE_SCREWS:
        cuts.append(centered(x, y, 2.8, FACE - 1, DEPTH + 1))
        cuts.append(centered(
            x, y, CASE_POST_WIDTH + 2 * CASE_POCKET_CLEARANCE,
            FACE - 1, FACE + CASE_POST_HEIGHT + CASE_POCKET_DEPTH_CLEARANCE,
        ))
    return solid, cuts, posts


def speaker_mount(inside):
    grille = []
    for row, length in enumerate((14.0, 20.0, 22.0, 20.0, 14.0)):
        y = SPEAKER_Y + (row - 2) * 2.25
        grille.append(box(SPEAKER_X - length / 2, SPEAKER_X + length / 2,
                          y - 0.65, y + 0.65, inside - 0.2, DEPTH + 1))

    x0, x1 = (SPEAKER_X - SPEAKER_POCKET_LENGTH / 2,
              SPEAKER_X + SPEAKER_POCKET_LENGTH / 2)
    y0, y1 = (SPEAKER_Y - SPEAKER_POCKET_WIDTH / 2,
              SPEAKER_Y + SPEAKER_POCKET_WIDTH / 2)
    rail_base = inside - SPEAKER_RAIL_HEIGHT
    rail_end = inside + 0.2
    # Three sides locate the speaker. The open end leaves room for its leads.
    rails = [
        box(x0, x1, y0 - SPEAKER_RAIL_WIDTH, y0, rail_base, rail_end),
        box(x0, x1, y1, y1 + SPEAKER_RAIL_WIDTH, rail_base, rail_end),
        box(x0 - SPEAKER_RAIL_WIDTH, x0, y0 - SPEAKER_RAIL_WIDTH,
            y1 + SPEAKER_RAIL_WIDTH, rail_base, rail_end),
    ]
    return grille, rails


def dht22_mount(inside):
    x0, x1, y0, y1 = DHT_FACE_BOUNDS
    clear = DHT_VENT_CLEARANCE
    vent = box(DHT_X + x0 - clear, DHT_X + x1 + clear,
                    DHT_Y + y0 - clear, DHT_Y + y1 + clear, inside - 0.2, DEPTH + 1)
    # The posts support the sensor side of the PCB. Their blind pilots stop
    # at the inside of the rear wall, so nothing pierces the outer face.
    seat = DEPTH - DHT_FACE_RECESS - DHT_FACE_TO_PCB
    outer, pilot = DHT_POST_WIDTH / 2, DHT_POST_PILOT / 2
    posts = []
    for offset_x, offset_y in DHT_HOLE_CENTERS:
        x, y = DHT_X + offset_x, DHT_Y + offset_y
        # Clear the slightly raised annular pad at the PCB seating surface.
        for half_opening, z0, z1 in (
            (1.35, seat, seat + 0.2),
            (pilot, seat + 0.2, inside + 0.2),
        ):
            posts.extend([
                box(x - outer, x - half_opening, y - outer, y + outer, z0, z1),
                box(x + half_opening, x + outer, y - outer, y + outer, z0, z1),
                box(x - half_opening, x + half_opening, y - outer, y - half_opening, z0, z1),
                box(x - half_opening, x + half_opening, y + half_opening, y + outer, z0, z1),
            ])
    return vent, posts


def dht11_mount(inside):
    clear = DHT_VENT_CLEARANCE
    vent = box(DHT11_X + 2 - clear, DHT11_X + 14 + clear,
               DHT11_TOP - 15.5 - clear, DHT11_TOP + clear,
               inside - 0.2, DEPTH + 1)
    seat = DHT11_Z + DHT11_PCB_FRONT
    screw_end = DHT11_Z + DHT11_PCB_BACK + 0.15
    posts = []
    for edge, outward, along_board in (
        (DHT11_X, -1, 9.0),
        (DHT11_X + DHT11_PCB_WIDTH, 1, 14.0),
    ):
        y = DHT11_TOP - along_board
        axis = edge + outward * DHT11_CLAMP_AXIS_OFFSET
        x0, x1 = sorted((edge, edge + outward * 3.25))
        pilot_left, pilot_right = axis - 0.85, axis + 0.85
        y0, y1 = y - 2.25, y + 2.25
        # Keep the shaft outside the PCB. The screw head spans the edge, and
        # a ledge under the component side supports the clamping load.
        posts.extend([
            box(x0, pilot_left, y0, y1, screw_end, inside + 0.2),
            box(pilot_right, x1, y0, y1, screw_end, inside + 0.2),
            box(pilot_left, pilot_right, y0, y - 0.85, screw_end, inside + 0.2),
            box(pilot_left, pilot_right, y + 0.85, y1, screw_end, inside + 0.2),
            box(pilot_left, pilot_right, y - 0.85, y + 0.85, screw_end + 4.3, inside + 0.2),
            box(*sorted((edge, edge - outward * 1.0)), y0, y1, seat, inside + 0.2),
        ])
    return vent, posts


FACES = [
    ((-1, 0, 0), (0, 4, 6, 2)), ((1, 0, 0), (1, 3, 7, 5)),
    ((0, -1, 0), (0, 1, 5, 4)), ((0, 1, 0), (2, 6, 7, 3)),
    ((0, 0, -1), (0, 2, 3, 1)), ((0, 0, 1), (4, 5, 7, 6)),
]


def mesh(solid, cuts, additions=(), *, z_planes=()):
    """Mesh exact rectangular CSG cells with conforming edges."""
    axes = [sorted({b[2 * axis + end] for b in [*solid, *cuts, *additions] for end in (0, 1)})
            for axis in range(3)]
    axes[2] = sorted(set(axes[2]).union(z_planes))
    intervals = [list(zip(axis, axis[1:])) for axis in axes]

    def contains(b, point):
        return all(b[2 * axis] < value < b[2 * axis + 1] for axis, value in enumerate(point))

    filled = set()
    for cell in product(*(range(len(interval)) for interval in intervals)):
        point = tuple(sum(intervals[axis][index]) / 2 for axis, index in enumerate(cell))
        if any(contains(b, point) for b in additions) or (
            any(contains(b, point) for b in solid) and not any(contains(b, point) for b in cuts)
        ):
            filled.add(cell)
    # Ensure each part is one printable, face-connected solid.
    pending = [next(iter(filled))]
    visited = set(pending)
    for cell in pending:
        for normal, _ in FACES:
            neighbor = tuple(i + j for i, j in zip(cell, normal))
            if neighbor in filled and neighbor not in visited:
                visited.add(neighbor)
                pending.append(neighbor)
    assert visited == filled
    for cell in sorted(filled):
        corners = [tuple(axes[k][cell[k] + ((n >> k) & 1)] for k in range(3)) for n in range(8)]
        for normal, face in FACES:
            if tuple(i + j for i, j in zip(cell, normal)) not in filled:
                a, b, c, d = (corners[i] for i in face)
                yield normal, (a, b, c)
                yield normal, (a, c, d)


def beveled_front():
    """Widen the throat at the exterior face with a continuous 45-degree bevel."""
    x0, x1, y0, y1 = GLASS_POCKET
    left, right, bottom, top = LIP_EDGES

    def expand(value, low, high, low_lip, high_lip):
        # Map the intermediate mesh vertices as well, preserving their order.
        throat_low = low + low_lip + LIP_BEVEL
        throat_high = high - high_lip - LIP_BEVEL
        if low < value <= throat_low:
            return low + (value - low) * low_lip / (low_lip + LIP_BEVEL)
        if throat_high <= value < high:
            return high - (high - value) * high_lip / (high_lip + LIP_BEVEL)
        if throat_low < value < throat_high:
            return value + LIP_BEVEL * (2 * (value - throat_low) / (throat_high - throat_low) - 1)
        return value

    def bevel(point):
        x, y, z = point
        if z == 0 and x0 <= x <= x1 and y0 <= y <= y1:
            return expand(x, x0, x1, left, right), expand(y, y0, y1, bottom, top), z
        return point

    for _, face in mesh(*front(), z_planes=(LIP_BEVEL,)):
        a, b, c = points = tuple(bevel(point) for point in face)
        u = [j - i for i, j in zip(a, b)]
        v = [j - i for i, j in zip(a, c)]
        cross = tuple(u[(i + 1) % 3] * v[(i + 2) % 3] - u[(i + 2) % 3] * v[(i + 1) % 3] for i in range(3))
        length = hypot(*cross)
        yield tuple(component / length for component in cross), points


def export(path, triangles, rear_part=False):
    # Match the slicer project's Y mirror while keeping the exterior face down.
    # Reverse each triangle after reflection to keep its normal outward.
    if rear_part:
        triangles = [((nx, ny, -nz), tuple((x - X0, y - Y0, DEPTH - z) for x, y, z in (a, c, b)))
                     for (nx, ny, nz), (a, b, c) in triangles]
    else:
        triangles = [((nx, -ny, nz), tuple((x - X0, Y1 - y, z) for x, y, z in (a, c, b)))
                     for (nx, ny, nz), (a, b, c) in triangles]
    edges = Counter()
    for _, (a, b, c) in triangles:
        edges.update(tuple(sorted(edge)) for edge in ((a, b), (b, c), (c, a)))
    assert all(count == 2 for count in edges.values()), f"{path.name} is not manifold"
    # Check the face winding as well as closure.
    for n, (a, b, c) in triangles:
        u = [j - i for i, j in zip(a, b)]
        v = [j - i for i, j in zip(a, c)]
        cross = tuple(u[(i + 1) % 3] * v[(i + 2) % 3] - u[(i + 2) % 3] * v[(i + 1) % 3] for i in range(3))
        assert sum(i * j for i, j in zip(n, cross)) > 0
    with path.open("wb") as output:
        output.write(b"Touch Screen Digital Clock enclosure".ljust(80, b"\0"))
        output.write(pack("<I", len(triangles)))
        for normal, points in triangles:
            output.write(pack("<12fH", *normal, *(x for point in points for x in point), 0))
    print(f"{path.name}: {len(triangles)} outward-facing triangles, closed manifold")


if __name__ == "__main__":
    folder = Path(__file__).resolve().parent
    export(folder / "clock-front.stl", list(beveled_front()))
    export(folder / "clock-rear.stl", list(mesh(*rear())), rear_part=True)
    export(folder / "clock-rear-dht11.stl", list(mesh(*rear(dht11=True))), rear_part=True)
