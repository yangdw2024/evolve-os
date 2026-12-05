def find_pairs(coords, box_len, cutoff):
    """Return all unique atom pairs (i, j) with i < j within PBC minimum-image `cutoff`.

    coords: list of [x, y, z] in [0, box_len)
    box_len: cubic periodic box length (> 0)
    cutoff: distance cutoff (0 < cutoff < box_len / 2)
    """
    n = len(coords)
    rc2 = cutoff * cutoff
    inv_box = 1.0 / box_len
    pairs = []
    for i in range(n - 1):
        xi, yi, zi = coords[i]
        for j in range(i + 1, n):
            xj, yj, zj = coords[j]
            dx = xj - xi
            dx -= box_len * round(dx * inv_box)
            dy = yj - yi
            dy -= box_len * round(dy * inv_box)
            dz = zj - zi
            dz -= box_len * round(dz * inv_box)
            if dx * dx + dy * dy + dz * dz < rc2:
                pairs.append((i, j))
    return pairs
