// Food search by name, through our own API.
//
// The server queries Open Food Facts and caches the result, so the browser makes
// no third-party request and repeated searches are free.

import { searchFoods as searchFoodsRequest } from "./api";
import { toBarcodeResult } from "./openFoodFacts";

export interface SearchResult {
  name: string;
  brand: string;
  calories: number;
  protein: number;
  carbs: number;
  fat: number;
  image: string;
  barcode: string;
}

export async function searchFoods(query: string): Promise<SearchResult[]> {
  const term = query.trim();
  if (!term) return [];

  try {
    const { results } = await searchFoodsRequest(term);
    return results.map((product) => {
      const flat = toBarcodeResult(product.barcode || "", product);
      return {
        name: flat.name,
        brand: flat.brand,
        calories: flat.calories,
        protein: flat.protein,
        carbs: flat.carbs,
        fat: flat.fat,
        image: flat.image,
        barcode: flat.barcode,
      };
    });
  } catch {
    return [];
  }
}