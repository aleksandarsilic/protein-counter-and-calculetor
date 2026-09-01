import { Router, Request, Response } from "express";
import { Item } from "../models/Item.js";

const router = Router();

// GET all items
router.get("/", async (_req: Request, res: Response) => {
  try {
    const items = await Item.find().sort({ createdAt: -1 });
    res.json(items);
  } catch (error) {
    res.status(500).json({ message: "Error fetching data", error });
  }
});

// POST new item
router.post("/", async (req: Request, res: Response) => {
  try {
    const { name, description } = req.body;
    const newItem = await Item.create({ name, description });
    res.status(201).json(newItem);
  } catch (error) {
    res.status(400).json({ message: "Error creating item", error });
  }
});

export default router;
