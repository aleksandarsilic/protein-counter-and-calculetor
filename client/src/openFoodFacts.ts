// Barcode lookup.
//
// The request goes to our own API, which proxies Open Food Facts and caches the
// answer. Going through the server keeps the browser's Content-Security-Policy at
// connect-src 'self' and means a repeat scan costs no upstream request.

import { lookupBarcode as lookupBarcodeRequest, type Nutriments } from "./api";

export interface BarcodeResult {
  found: boolean;
  barcode: string;
  name: string;
  calories: number;
  protein: number;
  carbs: number;
  fat: number;
  servingSize: string;
  brand: string;
  image: string;
}

function numberOr(value: number | null | undefined): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

export function toBarcodeResult(
  barcode: string,
  product: {
    name?: string;
    brand?: string;
    quantity?: string;
    image?: string;
    found?: boolean;
    nutriments?: Partial<Nutriments>;
  },
): BarcodeResult {
  const n = product.nutriments ?? {};
  return {
    found: product.found === true,
    barcode,
    name: product.name || "Packaged food",
    calories: Math.round(numberOr(n.energyKcal)),
    protein: round1(numberOr(n.proteinPer100g)),
    carbs: round1(numberOr(n.carbsPer100g)),
    fat: round1(numberOr(n.fatPer100g)),
    servingSize: product.quantity || "100g",
    brand: product.brand || "",
    image: product.image || "",
  };
}

export async function lookupBarcode(barcode: string): Promise<BarcodeResult> {
  try {
    const product = await lookupBarcodeRequest(barcode);
    return toBarcodeResult(barcode, product);
  } catch {
    // A failed lookup is an ordinary outcome for a scanner: the user just types
    // the details in. Keep the previous "not found" shape.
    return toBarcodeResult(barcode, {});
  }
}