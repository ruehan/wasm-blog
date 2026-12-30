const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
import { DRACOLoader } from "three/addons/loaders/DRACOLoader.js";
import * as T from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";
import { MeshoptDecoder } from "three/addons/libs/meshopt_decoder.module.js";

function dispose(root) {
  const resources = new Set();
  root.traverse((obj) => {
    if (obj.geometry) resources.add(obj.geometry);
    for (const mat of [obj.material].flat().filter(Boolean)) {
      resources.add(mat);
      for (const map of Object.values(mat))
        if (map?.isTexture) resources.add(map);
    }
  });
  for (const r of resources) {
    r.image?.close?.();
    r.dispose();
  }
}

// Resolve companion files from the current model only. Never fetch arbitrary
// URLs embedded in a local glTF.
async function load(car, signal) {
  const manager = new T.LoadingManager();
  const base = new URL(car.model, location.href);
  const resources = new Map(
    car.files.map((file) => [new URL(file, location.href).href, file]),
  );
  manager.setURLModifier((path) => {
    if (path.startsWith("data:") || path.startsWith("blob:")) return path;
    const url = new URL(path, base);
    if (car.local) {
      const name = decodeURIComponent(url.pathname.split("/").pop());
      if (car.local.has(name)) return car.local.get(name);
    } else if (resources.has(url.href)) return url.href;
    throw Error(uiText("모델에 필요한 파일이 누락됐습니다.", "Missing model files."));
  });
  const response = await fetch(base, { signal });
  if (!response.ok) throw Error(uiText("모델을 읽을 수 없습니다.", "Cannot read model."));
  const bytes = await response.arrayBuffer();
  signal.throwIfAborted();
  const draco = new DRACOLoader().setDecoderPath("/motors/").setWorkerLimit(2);
  const loader = new GLTFLoader(manager)
    .setMeshoptDecoder(MeshoptDecoder)
    .setDRACOLoader(draco);
  try {
    const gltf = await loader.parseAsync(
      bytes,
      car.local ? location.origin + "/" : new URL(".", base).href,
    );
    return gltf.scene;
  } finally {
    draco.dispose();
  }
}

export function stage(canvas, invalidate) {
  const renderer = new T.WebGLRenderer({
    canvas,
    alpha: true,
    antialias: true,
    powerPreference: "high-performance",
  });
  renderer.toneMapping = T.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 0.86;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  renderer.shadowMap.autoUpdate = false;
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(32, 1, 0.01, 120);
  const room = new RoomEnvironment(),
    gen = new T.PMREMGenerator(renderer);
  const env = gen.fromScene(room, 0.04);
  room.dispose();
  gen.dispose();
  scene.environment = env.texture;
  const key = new T.DirectionalLight(0xfff8ee, 2.1);
  key.position.set(-2, 7, 3);
  key.castShadow = true;
  Object.assign(key.shadow.camera, {
    left: -3,
    right: 3,
    top: 3,
    bottom: -3,
    near: 1,
    far: 15,
  });
  key.shadow.mapSize.set(2048, 2048);
  key.shadow.normalBias = 0.008;
  key.shadow.radius = 4;
  const rim = new T.DirectionalLight(0xcdeaff, 2.3);
  rim.position.set(1, 3, -5);
  const floor = new T.Mesh(
    new T.PlaneGeometry(25, 25),
    new T.ShadowMaterial({ opacity: 0.2, color: 0x1d2430 }),
  );
  floor.rotation.x = -Math.PI / 2;
  floor.receiveShadow = true;
  scene.add(key, rim, floor);
  const orbit = new OrbitControls(camera, canvas);
  orbit.enableDamping = true;
  orbit.dampingFactor = 0.12;
  orbit.minDistance = 0.45;
  orbit.maxDistance = 24;
  orbit.enablePan = false;
  orbit.autoRotateSpeed = 1.25;
  let frame = 0,
    visible = false,
    carModel,
    distance = 7,
    previous = 0,
    dead = false;
  function request() {
    if (visible && !frame && !dead) frame = requestAnimationFrame(draw);
  }
  function draw(now) {
    frame = 0;
    if (!visible || dead) return;
    const moved = orbit.update(Math.min(0.06, (now - previous) / 1000));
    previous = now;
    renderer.render(scene, camera);
    if (moved || orbit.autoRotate) request();
  }
  orbit.addEventListener("change", request);
  orbit.addEventListener("start", () => {
    orbit.autoRotate = false;
    invalidate(false);
  });
  function resize() {
    const { clientWidth: w, clientHeight: h } = canvas;
    if (!w || !h) return;
    renderer.setPixelRatio(
      Math.min(devicePixelRatio, Math.sqrt(8500000 / (w * h))),
    );
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    const next = Math.max(5.65, 8.7 / camera.aspect);
    camera.position
      .sub(orbit.target)
      .multiplyScalar(next / distance)
      .add(orbit.target);
    distance = next;
    orbit.maxDistance = distance * 3;
    request();
  }
  const ro = new ResizeObserver(resize);
  ro.observe(canvas);
  function reset() {
    orbit.target.set(0, 0, 0);
    camera.position.set(-0.91, 0.34, 1).normalize().multiplyScalar(distance);
    orbit.update();
    request();
  }
  return {
    async show(car, signal) {
      if (carModel) {
        scene.remove(carModel);
        dispose(carModel);
        carModel = null;
      }
      request();
      const model = await load(car, signal);
      if (dead || signal.aborted) {
        dispose(model);
        return;
      }
      const bounds = new T.Box3().setFromObject(model, true);
      const size = bounds.getSize(new T.Vector3());
      const scale = 4 / Math.max(size.x, size.y, size.z);
      if (!Number.isFinite(scale) || scale <= 0) {
        dispose(model);
        throw Error("Empty model");
      }
      carModel = new T.Group();
      carModel.add(model);
      model.position.sub(bounds.getCenter(new T.Vector3()));
      carModel.scale.setScalar(scale);
      model.traverse((child) => {
        if (child.isMesh) child.castShadow = true;
      });
      floor.position.y = (-size.y * scale) / 2 - 0.005;
      scene.add(carModel);
      renderer.shadowMap.needsUpdate = true;
      resize();
      reset();
    },
    visible(value) {
      visible = value;
      if (value) {
        resize();
        request();
      }
    },
    spin(value) {
      orbit.autoRotate = value;
      request();
    },
    zoom(factor) {
      const p = camera.position.sub(orbit.target);
      p.setLength(
        T.MathUtils.clamp(
          p.length() * factor,
          orbit.minDistance,
          orbit.maxDistance,
        ),
      ).add(orbit.target);
      request();
    },
    reset,
    destroy() {
      dead = true;
      cancelAnimationFrame(frame);
      ro.disconnect();
      orbit.dispose();
      dispose(scene);
      env.dispose();
      key.shadow.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
}
