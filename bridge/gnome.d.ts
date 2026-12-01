declare module 'gi://Clutter';
declare module 'gi://Gio';
declare module 'gi://GLib';
declare module 'gi://St';
declare module 'resource:///org/gnome/shell/extensions/extension.js';
declare module 'resource:///org/gnome/shell/misc/ibusManager.js';
declare module 'resource:///org/gnome/shell/ui/boxpointer.js';
declare module 'resource:///org/gnome/shell/ui/keyboard.js';
declare module 'resource:///org/gnome/shell/ui/main.js';
declare module 'resource:///org/gnome/shell/ui/panelMenu.js';
declare module 'resource:///org/gnome/shell/ui/status/keyboard.js';

declare function logError(error: unknown): void;

declare const global: {stage: any};
