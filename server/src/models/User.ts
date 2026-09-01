import mongoose, { Schema, Document } from "mongoose";

export interface IUser extends Document {
  fullName: string;
  email: string;
  password: string;
  isVerified: boolean;
  verifyCode: string | null;
  verifyCodeExpires: Date | null;
  weightKg: number | null;
  heightCm: number | null;
  age: number | null;
  createdAt: Date;
}

const UserSchema = new Schema<IUser>({
  fullName: { type: String, required: true },
  email: { type: String, required: true, unique: true, lowercase: true, trim: true },
  password: { type: String, required: true },
  isVerified: { type: Boolean, default: false },
  verifyCode: { type: String, default: null },
  verifyCodeExpires: { type: Date, default: null },
  weightKg: { type: Number, default: null },
  heightCm: { type: Number, default: null },
  age: { type: Number, default: null },
  createdAt: { type: Date, default: Date.now },
});

export const User = mongoose.model<IUser>("User", UserSchema);
