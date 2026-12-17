#pragma once

#include "game.h"
#include <array>
#include <cstring>

// Keep only the GUID. SharedBase reconstructs the cached hash on the first lookup.
using LootId = std::array<uint8_t, 16>;
struct LootPropertyId {
    LootId core;
    uint32_t hash;
};
static_assert(sizeof(LootPropertyId) == 20);

struct LootScene {
    void* scene;
    void* dynamicTable;
    void* (*lookup)(void*, const LootPropertyId*, int);
    bool (*read)(const void*, void*, size_t);

    // The Script interaction list can contain a removed object. Never dispatch a method
    // on a list entry to discover its type or ID. GameApiInit checks both getter layouts.
    bool identify(Entity e, LootId& id) const {
        if (!scene || !e)
            return false;
        struct Header {
            void* table;
            uint8_t unused[0x1c8 - sizeof(void*)];
            void* registration;
        } header;
        if (!read(e.e, &header, sizeof(header)) || header.table != dynamicTable || !header.registration)
            return false;
        const void* key = nullptr;
        const uintptr_t address = reinterpret_cast<uintptr_t>(header.registration);
        if (address > UINTPTR_MAX - 0x10 ||
            !read(reinterpret_cast<const void*>(address + 0x10), &key, sizeof(key)) ||
            !key || !read(key, id.data(), id.size()) || id == LootId{})
            return false;
        LootPropertyId property{id, 0};
        return lookup(scene, &property, 0) == e.e;
    }

    bool matches(Entity e, const LootId& expected) const {
        LootId actual;
        return identify(e, actual) && actual == expected;
    }
};

LootScene CurrentLootScene();
bool LootSessionReady();
