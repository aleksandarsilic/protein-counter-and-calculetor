import { Router, Request, Response } from "express";
import bcrypt from "bcryptjs";
import crypto from "crypto";
import jwt from "jsonwebtoken";
import { User } from "../models/User.js";
import { sendVerificationEmail } from "../config/mailer.js";
import { CREDENTIALS } from "../config/credentials.js";

const router = Router();

const CODE_TTL_MS = 10 * 60 * 1000; // 10 minutes
const CODE_LENGTH = 5;

function generateCode(): string {
  return crypto.randomInt(0, 10 ** CODE_LENGTH).toString().padStart(CODE_LENGTH, "0");
}

function signToken(userId: string): string {
  return jwt.sign({ sub: userId }, CREDENTIALS.JWT_SECRET, {
    expiresIn: CREDENTIALS.JWT_EXPIRES_IN,
  } as jwt.SignOptions);
}

async function issueCode(user: { _id: unknown }, email: string): Promise<void> {
  const code = generateCode();
  await User.findByIdAndUpdate(user._id, {
    verifyCode: code,
    verifyCodeExpires: new Date(Date.now() + CODE_TTL_MS),
    isVerified: false,
  });
  await sendVerificationEmail(email, code);
}

router.post("/signup", async (req: Request, res: Response) => {
  try {
    const { fullName, email, password } = req.body;

    if (!fullName || !email || !password) {
      return res.status(400).json({ message: "All fields are required." });
    }

    if (typeof password !== "string" || password.length < 8) {
      return res.status(400).json({ message: "Password must be at least 8 characters." });
    }

    const normalizedEmail = String(email).toLowerCase().trim();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(normalizedEmail)) {
      return res.status(400).json({ message: "Email address is not valid." });
    }

    const existing = await User.findOne({ email: normalizedEmail });
    if (existing) {
      return res.status(409).json({ message: "An account with this email already exists." });
    }

    const hashedPassword = await bcrypt.hash(password, 10);

    const user = await User.create({
      fullName,
      email: normalizedEmail,
      password: hashedPassword,
    });

    try {
      await issueCode(user, normalizedEmail);
    } catch (mailErr) {
      // If sending the email fails, we don't block signup, but we let the client know.
      console.error("Error sending verification email:", mailErr);
      return res.status(201).json({
        message: "Account created, but sending the verification code failed. Try resending the code.",
        email: normalizedEmail,
        emailSendFailed: true,
      });
    }

    res.status(201).json({
      message: "Verification code sent to your email.",
      email: normalizedEmail,
    });
  } catch (error) {
    console.error("Error in /auth/signup:", error);
    res.status(500).json({ message: "Server error." });
  }
});

router.post("/verify", async (req: Request, res: Response) => {
  try {
    const { email, code } = req.body;

    if (!email || !code || !String(code).match(/^\d{5}$/)) {
      return res.status(400).json({ message: "Invalid code." });
    }

    const user = await User.findOne({ email: String(email).toLowerCase().trim() });
    if (!user) {
      return res.status(404).json({ message: "User not found." });
    }

    if (user.isVerified) {
      const token = signToken(user._id.toString());
      return res.json({ message: "Account is already verified.", token, user: publicUser(user) });
    }

    if (!user.verifyCode || user.verifyCode !== String(code)) {
      return res.status(400).json({ message: "Wrong code. Check your email." });
    }

    if (!user.verifyCodeExpires || user.verifyCodeExpires.getTime() < Date.now()) {
      return res.status(400).json({ message: "Code expired. Request a new one." });
    }

    user.isVerified = true;
    user.verifyCode = null;
    user.verifyCodeExpires = null;
    await user.save();

    const token = signToken(user._id.toString());
    res.json({ message: "Account successfully verified.", token, user: publicUser(user) });
  } catch (error) {
    console.error("Error in /auth/verify:", error);
    res.status(500).json({ message: "Server error." });
  }
});

router.post("/resend-code", async (req: Request, res: Response) => {
  try {
    const { email } = req.body;
    if (!email) {
      return res.status(400).json({ message: "Email is required." });
    }

    const user = await User.findOne({ email: String(email).toLowerCase().trim() });
    if (!user) {
      return res.status(404).json({ message: "User not found." });
    }

    if (user.isVerified) {
      return res.status(400).json({ message: "Account is already verified." });
    }

    try {
      await issueCode(user, user.email);
    } catch (mailErr) {
      console.error("Error sending code:", mailErr);
      return res.status(500).json({ message: "Could not send the code. Try again." });
    }

    res.json({ message: "A new code has been sent." });
  } catch (error) {
    console.error("Error in /auth/resend-code:", error);
    res.status(500).json({ message: "Server error." });
  }
});

// Checks whether an account already exists for an email. The client uses this
// to decide between the signup form and the login form.
router.post("/check-email", async (req: Request, res: Response) => {
  try {
    const { email } = req.body;
    if (!email) {
      return res.status(400).json({ message: "Email is required." });
    }
    const user = await User.findOne({ email: String(email).toLowerCase().trim() });
    res.json({ exists: !!user });
  } catch (error) {
    console.error("Error in /auth/check-email:", error);
    res.status(500).json({ message: "Server error." });
  }
});

// Logs an existing user in with their email and password.
router.post("/login", async (req: Request, res: Response) => {
  try {
    const { email, password } = req.body;
    if (!email || !password) {
      return res.status(400).json({ message: "Email and password are required." });
    }

    const user = await User.findOne({ email: String(email).toLowerCase().trim() });
    if (!user) {
      return res.status(404).json({ message: "No account with this email." });
    }

    if (!user.password) {
      return res
        .status(401)
        .json({ message: "This account cannot be logged in with a password." });
    }

    const match = await bcrypt.compare(String(password), user.password);
    if (!match) {
      return res.status(401).json({ message: "Incorrect password." });
    }

    // Unverified accounts must verify first.
    if (!user.isVerified) {
      try {
        await issueCode(user, user.email);
      } catch (mailErr) {
        console.error("Error sending code during login:", mailErr);
      }
      return res.status(200).json({
        message: "Please verify your email to log in.",
        needsVerification: true,
        email: user.email,
      });
    }

    const token = signToken(user._id.toString());
    res.json({
      message: "Logged in successfully.",
      token,
      user: publicUser(user),
    });
  } catch (error) {
    console.error("Error in /auth/login:", error);
    res.status(500).json({ message: "Server error." });
  }
});

function publicUser(user: {
  _id: unknown;
  fullName: string;
  email: string;
  isVerified: boolean;
  weightKg: number | null;
  heightCm: number | null;
  age: number | null;
}) {
  return {
    id: user._id,
    fullName: user.fullName,
    email: user.email,
    isVerified: user.isVerified,
    weightKg: user.weightKg ?? null,
    heightCm: user.heightCm ?? null,
    age: user.age ?? null,
  };
}

// Save profile (age/weight/height). Expects metric values: weightKg and heightCm.
// Identifies the user by email: { email }.
router.put("/profile", async (req: Request, res: Response) => {
  try {
    const { email, age, weightKg, heightCm } = req.body;

    if (!email) {
      return res.status(400).json({ message: "Email is required." });
    }

    const ageValue =
      age === undefined || age === null || age === "" ? null : Number(age);
    const weight =
      weightKg === undefined || weightKg === null || weightKg === ""
        ? null
        : Number(weightKg);
    const height =
      heightCm === undefined || heightCm === null || heightCm === ""
        ? null
        : Number(heightCm);

    if (
      ageValue !== null &&
      (Number.isNaN(ageValue) || ageValue < 1 || ageValue > 120)
    ) {
      return res.status(400).json({ message: "Age is not valid." });
    }

    if (
      weight !== null &&
      (Number.isNaN(weight) || weight <= 0 || weight > 500)
    ) {
      return res.status(400).json({ message: "Weight is not valid." });
    }

    if (
      height !== null &&
      (Number.isNaN(height) || height <= 0 || height > 250)
    ) {
      return res.status(400).json({ message: "Height is not valid." });
    }

    const user = await User.findOneAndUpdate(
      { email: String(email).toLowerCase().trim() },
      { age: ageValue, weightKg: weight, heightCm: height },
      { new: true }
    );

    if (!user) {
      return res.status(404).json({ message: "User not found." });
    }

    res.json({ message: "Profile saved.", user: publicUser(user) });
  } catch (error) {
    console.error("Error in PUT /auth/profile:", error);
    res.status(500).json({ message: "Server error." });
  }
});

// Returns the current user from the JWT in the Authorization header.
// Used to restore a session after a page reload.
router.get("/me", async (req: Request, res: Response) => {
  try {
    const header = req.headers.authorization || "";
    const token = header.startsWith("Bearer ") ? header.slice(7) : "";
    if (!token) {
      return res.status(401).json({ message: "Not authorized." });
    }

    let payload: { sub?: string };
    try {
      payload = jwt.verify(token, CREDENTIALS.JWT_SECRET) as { sub?: string };
    } catch {
      return res.status(401).json({ message: "Invalid or expired session." });
    }

    const user = await User.findById(payload.sub);
    if (!user) {
      return res.status(404).json({ message: "User not found." });
    }

    res.json({ user: publicUser(user) });
  } catch (error) {
    console.error("Error in GET /auth/me:", error);
    res.status(500).json({ message: "Server error." });
  }
});

export default router;
