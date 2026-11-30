// On-device food recognition using TensorFlow.js + MobileNet.
// Runs entirely in the browser with no API key. Accuracy is limited to the
// ImageNet classes MobileNet knows, so this is a "less accurate" estimate.

// Everything (tfjs + mobilenet) is loaded lazily on demand so the heavy model
// code is only downloaded when the user actually scans a photo.

let mobilenetPromise: Promise<any> | null = null;

function getModel(): Promise<any> {
  if (!mobilenetPromise) {
    mobilenetPromise = import("@tensorflow-models/mobilenet").then((mod) =>
      mod.load({ version: 1, alpha: 0.25 })
    );
  }
  return mobilenetPromise;
}

export interface RecognitionResult {
  label: string;
  probability: number;
}

// Classify an image element (an <img> or <canvas>) and return the top match.
export async function recognizeFood(
  image: HTMLImageElement | HTMLCanvasElement | HTMLVideoElement
): Promise<RecognitionResult | null> {
  try {
    const model = await getModel();
    const predictions = await model.classify(image, 5);
    if (!predictions || predictions.length === 0) return null;
    const top = predictions[0];
    return {
      label: String(top.className || top.label || "").toLowerCase(),
      probability: Number(top.probability ?? 0),
    };
  } catch (err) {
    console.error("On-device recognition failed:", err);
    return null;
  }
}

// Free the tensors / model (optional, called when leaving the feature).
export async function disposeModel(): Promise<void> {
  if (mobilenetPromise) {
    try {
      const model = await mobilenetPromise;
      if (model && typeof model.dispose === "function") model.dispose();
    } catch {
      // ignore
    }
    mobilenetPromise = null;
  }
}
