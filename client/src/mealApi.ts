// Recipes, through our own API.
//
// The server calls TheMealDB and caches the result. Ingredients and instructions
// arrive already split into lists, so this file no longer walks the upstream's
// flat strIngredient1..20 fields.

import {
  fetchRecipe as fetchRecipeRequest,
  fetchSuggestions as fetchSuggestionsRequest,
} from "./api";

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

export async function fetchSuggestions(): Promise<MealSuggestion[]> {
  try {
    const { meals } = await fetchSuggestionsRequest(30);
    return meals.map((meal) => ({
      idMeal: meal.id,
      strMeal: meal.name,
      strMealThumb: meal.image,
    }));
  } catch {
    return [];
  }
}

export async function fetchRecipe(id: string): Promise<Recipe | null> {
  try {
    const recipe = await fetchRecipeRequest(id);
    return {
      idMeal: recipe.id,
      strMeal: recipe.name,
      strMealThumb: recipe.image,
      strCategory: recipe.category ?? "",
      // Joined for display; the split steps remain available as `instructions`
      // on the API response for anyone who wants them.
      strInstructions: recipe.instructionsText,
      ingredients: recipe.ingredients,
    };
  } catch {
    return null;
  }
}