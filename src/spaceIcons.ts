// Les icônes et les emojis qu'un espace peut prendre à la place de sa lettre.
// La valeur enregistrée est vide (la lettre), « icon:nom » ou « emoji:🙂 ».
import type { Component } from "vue";
import {
  Anchor, Apple, Archive, Baby, Banknote, Bike, BookOpen, Box, Briefcase, Building2, Calendar, Camera, Car, ChartColumn,
  ChefHat, Code, Coffee, Compass, Cpu, Dog, Dumbbell, FileText, Flag, FlaskConical, Folder, Gamepad2, Gift, Globe,
  GraduationCap, Hammer, Heart, House, Key, Leaf, Lightbulb, MapPin, Music, Newspaper, Package, Palette, PawPrint,
  PenTool, Phone, Plane, Receipt, Rocket, Scale, Scissors, Shield, ShoppingCart, Sprout, Star, Stethoscope, Store,
  Target, Tent, Truck, Trophy, Users, Utensils, Wallet, Wrench,
} from "@lucide/vue";

export const spaceIcons: Record<string, Component> = {
  folder: Folder, briefcase: Briefcase, building: Building2, store: Store, users: Users, file: FileText,
  calendar: Calendar, chart: ChartColumn, receipt: Receipt, wallet: Wallet, banknote: Banknote, scale: Scale,
  house: House, key: Key, heart: Heart, baby: Baby, dog: Dog, paw: PawPrint,
  truck: Truck, car: Car, bike: Bike, plane: Plane, anchor: Anchor, pin: MapPin,
  globe: Globe, compass: Compass, tent: Tent, box: Box, package: Package, archive: Archive,
  wrench: Wrench, hammer: Hammer, scissors: Scissors, pen: PenTool, palette: Palette, camera: Camera,
  music: Music, book: BookOpen, newspaper: Newspaper, school: GraduationCap, flask: FlaskConical, code: Code,
  cpu: Cpu, idea: Lightbulb, rocket: Rocket, target: Target, flag: Flag, star: Star,
  trophy: Trophy, gift: Gift, cart: ShoppingCart, food: Utensils, chef: ChefHat, coffee: Coffee,
  apple: Apple, leaf: Leaf, sprout: Sprout, health: Stethoscope, sport: Dumbbell, game: Gamepad2,
  phone: Phone, shield: Shield,
};

export const spaceEmojis = (
  "📁 💼 🏢 🏪 👥 📄 📅 📊 🧾 💰 💶 ⚖️ 🏠 🔑 ❤️ 👶 🐶 🐱 🚚 🚗 🚲 ✈️ ⚓ 📍 🌍 🧭 ⛺ 📦 🗄️ 🔧 🔨 ✂️ ✏️ 🎨 📷 🎵 " +
  "📚 📰 🎓 🧪 💻 🤖 💡 🚀 🎯 🚩 ⭐ 🏆 🎁 🛒 🍽️ 👨‍🍳 ☕ 🍎 🌿 🌱 🩺 🏋️ 🎮 📞 🛡️ 🔥 ✨ 🌙 ☀️ 🌈 🎉 🧸 🛠️ 🏥 🏗️ 🧳"
).split(" ");

/** Le premier caractère visible, un emoji composé compris ; vide si ce n'est pas un emoji. */
export function firstEmoji(text: string): string {
  const first = [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text.trim())][0]?.segment ?? "";
  return /\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(first) ? first : "";
}
