# Galpi OS

[한국어](README.md) · **English**

Galpi OS is a personal blog built as a desktop in Rust and WebAssembly. Open the workshop on the racetrack to read development notes, or visit the pit to explore race cars I modeled in 3D. Writing, photography, music, and 3D work each have their own app.

[Open the desktop in English](https://wasm-blog.vercel.app/?lang=en) · [Open in Korean](https://wasm-blog.vercel.app/?lang=ko) · [Read posts](https://wasm-blog.vercel.app/read/?lang=en) · [RSS](https://wasm-blog.vercel.app/feed.xml)

[![The Galpi OS desktop with three cars on the circuit, a workshop, a control tower, a pit, and the app dock](docs/galpi-desktop-en.jpg)](https://wasm-blog.vercel.app/?lang=en)

**Try following a car.** With no windows visible, click or tap a car to follow it around the circuit. Pick another car to switch the camera, or tap an empty spot or press `Esc` to return to the full circuit.

## Explore the circuit

| Landmark | App | What you can do |
| --- | --- | --- |
| Workshop | [Dev Notes](https://wasm-blog.vercel.app/dev/?lang=en) | Browse by category or series, jump between sections using the table of contents, and read in focus mode. |
| Camera | [Gallery](https://wasm-blog.vercel.app/gallery/?lang=en) | Explore photos by location and year on the map, then open an album. |
| Turntable | [Music](https://wasm-blog.vercel.app/music/?lang=en) | Read the stories behind each selection between YouTube tracks. |
| Pit | [Garage](https://wasm-blog.vercel.app/garage/?lang=en) | Compare 4K renders with an interactive 3D model of each car. |
| Tower | [Profile](https://wasm-blog.vercel.app/profile/?lang=en) | Explore six sections covering my work, skills, approach to software, motorsport, and other interests. |

On the first visit, Galpi OS opens in Korean if the browser’s primary language is Korean and in English otherwise. The browser remembers the language you choose on the lock screen or in Quick settings. The [Wasm desktop](src/lang.rs), [Studio, sign-in screen, and standalone reader](web/language.js) share that preference. The profile has separate [Korean](content/profile.json) and [English](content/profile.en.json) versions. Posts stay in the language they were written in.

## Running Wasm apps inside Wasm

The first Wasm module the browser runs is the desktop. Inside it, a [kernel written in Rust](src/kernel.rs) uses `wasmi` to run [individual Wasm apps](apps/). The [build script](build.rs) compiles each of the 12 apps into its own module.

Here’s what happens when you open a Markdown document in Files.

1. [Files](apps/files.rs) sends the selected file ID to the kernel.
2. The kernel looks up the document in the [virtual file system](src/vfs.rs) and queues an `OPEN` message for the reader.
3. Once its `READ` request succeeds, the [reader](apps/reader.rs) stores the document ID in its own linear memory. The desktop uses the [parsed Markdown](src/content.rs) to draw the article and its table of contents.
4. The [window manager](src/wm.rs) displays both windows. The [tiling algorithm](src/tiling.rs) uses the screen’s aspect ratio and each window’s minimum dimensions to decide whether to place them side by side or stack them vertically.

Minimizing an app preserves its process ID and memory. Closing and reopening it creates a new process with a new ID. Apps communicate with the kernel through a [shared ABI](apps/abi.rs). The kernel gives each event a budget of 20,000 fuel units. If processing fails, the kernel discards the event’s changes and stops the affected app.

## Why the circuit and windows render separately

The cars keep moving while the article above them stays still until you scroll. The circuit and desktop occupy separate layers, so each can update independently.

### Circuit · WebGL 2

[Rust](src/circuit.rs) generates the track and car geometry, calculates each car’s position, and controls the tracking camera. When the camera is stationary, the [WebGL renderer](web/circuit.js) caches the scenery’s color and depth. The depth data lets a bridge hide a passing car even when only the cars are redrawn.

The desktop adjusts the animation rate based on **how much of the track is visible**. It projects sample points along the course onto the screen and checks which ones are covered. Overlapping windows can only obscure a given point once.

| Desktop state | Target circuit frame rate |
| --- | ---: |
| Entire track visible | 120 fps |
| Part of the track covered or camera following a car | 60 fps |
| At least half the track covered | 30 fps |
| Garage visible or a window maximized | Paused |

Actual frame rates depend on the device and display. The animation also pauses when the browser tab is hidden.

### Desktop · WebGPU

At startup, the [browser adapter](web/host.js) loads the desktop Wasm module and the public content bundle at `/volume` in parallel. The [boot animation](web/index.html) plays while they load. Visitors entering through the home page then see the [lock screen](src/lock.rs).

A [WebGPU worker](web/scene.js) receives drawing commands from Rust and composites the windows on an `OffscreenCanvas`. The [text renderer](src/gpu.rs) rasterizes glyphs at the display’s pixel density and caches them in a texture atlas. When a window’s contents stay the same during an animation, the compositor can reposition and resize its existing texture.

If WebGPU is unavailable or the GPU device is lost, the [CPU compositor](src/compositor.rs) takes over using `tiny-skia`. Running apps retain their state.

## Garage · 4K renders and real-time 3D

[![The Garage collection showing the Genesis GMR-001 in the Le Mans pit lane and the Hyundai i20 N Rally1 Hybrid in the Rally Japan service park](docs/galpi-garage-en.jpg)](https://wasm-blog.vercel.app/garage/?lang=en)

- [Hyundai Elantra N TCR #831 · #105 · #33](garage/elantra-n-tcr/car.json) — Switch between the Nürburgring 24 Hours, Macau and IMSA Canada entries without changing the camera angle.
- [Genesis GMR-001 #17](garage/gmr-001/car.json) — Compare the Le Mans and regular season liveries from four matching camera angles in the Le Mans pit lane.
- [Hyundai i20 N Rally1 Hybrid #11](garage/rally-japan/car.json) — Zoom in on four renders or switch to the 360° view to explore the car and its surroundings in a recreation of the Rally Japan service park.

Vehicle assets are kept out of the startup bundle. The [Garage build script](scripts/build-garage.mjs) generates covers and thumbnails. Selecting a car in the [collection](web/collection.js) opens its dedicated viewer. Entering the 360° view loads the meshes for the car and its surroundings. Returning to the collection closes the viewer document to release graphics resources.

## From Studio to publication

[Studio](web/studio.js) is the editor for posts, photo albums, and music collections. Saving and publishing are separate operations, so work can continue on a published piece without changing what visitors see.

**Saving and restoring revisions.** Each server save creates a revision in Neon PostgreSQL. If `v2` is public and you save `v3`, visitors continue to see `v2`. The [revision viewer](src/revision.rs) compares source text line by line. Restoring a revision copies its text and photos into a new revision.

**Photos and location privacy.** Originals live in private Vercel Blob storage. When [creating public copies](publication.mjs), the publishing service corrects image orientation and removes EXIF metadata. The editor lets you [choose a location setting for each photo](web/places.js). You can keep the location private, share the nearest city center, or share exact coordinates. The album stores the location you choose to share separately from the image.

**Publishing and scheduling.** The editor preview and publishing API use the [same Rust validation code](src/draft.rs). A [single transaction](db/postgres.mjs) records the revision to publish and its file list. For scheduled releases, a [PostgreSQL view](db/migrations/005_management.sql) selects the appropriate revision at query time.

**Updating the site without redeploying.** The [public API on Vercel](api/public.mjs) serves the same published revisions to the desktop and the web reader. The desktop loads `/volume`, then a [service worker](web/sw.js) compares file hashes to fetch only the changes. The [server-side Wasm gateway](src/gateway.rs) uses the same data to generate [standalone HTML](https://wasm-blog.vercel.app/read/?lang=en), the [RSS feed](https://wasm-blog.vercel.app/feed.xml), the [sitemap](https://wasm-blog.vercel.app/sitemap.xml), and social preview images.
