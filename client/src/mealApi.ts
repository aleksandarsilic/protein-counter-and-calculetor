// TheMealDB API - free, no API key needed for basic usage.
// Provides online meal images and step-by-step cooking instructions.

export interface MealSuggestion {
  idMeal: string;
  strMeal: string;
  strMealThumb: string;
}

export interface Recipe {
  idMeal: string;
  strMeal: string;
  strMealThumb: string;
  strCategory: string;
  strInstructions: string;
  ingredients: { name: string; measure: string }[];
}

const BASE = "https://www.themealdb.com/api/json/v1/1";

// High-protein categories to show. Each maps to a search/filter call.
const CATEGORIES = ["Chicken", "Beef", "Pork", "Seafood"];

export async function fetchSuggestions(): Promise<MealSuggestion[]> {
  const all: MealSuggestion[] = [];
  for (const cat of CATEGORIES) {
    try {
      const res = await fetch(`${BASE}/filter.php?c=${encodeURIComponent(cat)}`);
      const data = await res.json();
      if (data && data.meals) {
        all.push(...data.meals);
      }
    } catch {
      // ignore a failed category
    }
  }
  // Return a deduplicated, capped list shuffled a bit for variety.
  const unique = all.filter(
    (m, i, arr) => arr.findIndex((x) => x.idMeal === m.idMeal) === i
  );
  return unique.slice(0, 30);
}

export async function fetchRecipe(id: string): Promise<Recipe | null> {
  try {
    const res = await fetch(`${BASE}/lookup.php?i=${id}`);
    const data = await res.json();
    const meal = data && data.meals && data.meals[0];
    if (!meal) return null;

    const ingredients: { name: string; measure: string }[] = [];
    for (let i = 1; i <= 20; i++) {
      const name = meal[`strIngredient${i}`];
      const measure = meal[`strMeasure${i}`];
      if (name) {
        ingredients.push({ name, measure: measure || "" });
      }
    }

    return {
      idMeal: meal.idMeal,
      strMeal: meal.strMeal,
      strMealThumb: meal.strMealThumb,
      strCategory: meal.strCategory,
      strInstructions: meal.strInstructions,
      ingredients,
    };
  } catch {
    return null;
  }
}
