import "dotenv/config";
import express, { Application } from "express";
import cors from "cors";
import { connectDB } from "./config/db.js";
import { CREDENTIALS } from "./config/credentials.js";
import itemsRouter from "./routes/items.js";
import authRouter from "./routes/auth.js";

const app: Application = express();
const PORT = CREDENTIALS.PORT;

app.use(cors({ origin: CREDENTIALS.CLIENT_URL }));
app.use(express.json());

app.get("/api/health", (_req, res) => {
  res.json({ status: "ok", message: "Server is running" });
});

app.use("/api/items", itemsRouter);
app.use("/api/auth", authRouter);

async function start() {
  await connectDB();
  app.listen(PORT, () => {
    console.log(`Server started at http://localhost:${PORT}`);
  });
}

start();