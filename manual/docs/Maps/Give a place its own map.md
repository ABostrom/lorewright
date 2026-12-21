---
components: [guide]
status: done
summary: A city map inside the world map, with its districts on it
area: "[[Maps]]"
audience: writer
uses:
  - "[[Nested maps]]"
  - "[[Map panel]]"
  - "[[lorewright maps]]"
---
# Give a place its own map

## Steps

1. **In the app**: open the place on the world map, **Edit map**, **Give <place> a map…**, and pick
   the picture. Or:

   ```
   lorewright maps new "Lion's Rest" "C:\Pictures\lions-rest-plan.jpg"
   ```

   The picture is copied to `images/maps/` and `maps/Lion's Rest.json` is started with
   `"of": "Lion's Rest"`.
2. **Go in**: double-click the ringed place. Place its districts and buildings as on the world map.

   ```
   lorewright maps place "Lion's Rest" "Old Gate" --at 0.41,0.63
   lorewright maps find "Old Gate"
   ```

3. Notes placed there get their [[Place maps]] cropped from the city map, and buildings that
   **Generate** makes inside the town are pinned on it.
