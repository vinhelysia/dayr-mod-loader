package com.rebase.dayrmodloader;

public final class ModEntry {
    public enum Kind {
        FOLDER_LUA,
        FLAT_JSON
    }

    public final String id;
    public final String name;
    public final String version;
    public final String author;
    public final String description;
    public final String entryScript;
    public final Kind kind;
    public final boolean enabled;
    public final String storageName;
    public final boolean hasJson;
    public final String preview;
    public final String iconPath;

    public ModEntry(
            String id,
            String name,
            String version,
            String author,
            String description,
            String entryScript,
            Kind kind,
            boolean enabled,
            String storageName,
            boolean hasJson,
            String preview,
            String iconPath
    ) {
        this.id = id;
        this.name = name;
        this.version = version;
        this.author = author;
        this.description = description;
        this.entryScript = entryScript;
        this.kind = kind;
        this.enabled = enabled;
        this.storageName = storageName;
        this.hasJson = hasJson;
        this.preview = preview;
        this.iconPath = iconPath;
    }
}
