# Tasks

## 1. Scope

- [ ] 1.1 Agree with the user the object/collider types and interactions in scope.

## 2. Interaction tests (in game, announce first)

- [ ] 2.1 Crates and slabs/plates: push/move, jump/climb/stand, focus/use/activation; with physics added/released.
- [ ] 2.2 Hero walks along an elongated object when it starts falling: support, relative movement, landing,
      no hang/clip/throw-off. Idle crate drops do not cover this.
- [ ] 2.3 Other shapes, non-unit scale, rotating/moving platforms.

## 3. Persistence

- [ ] 3.1 Save/load of physical objects and their state.
- [ ] 3.2 "Bake" live changes into world files through `risen-formats`.
- [ ] 3.3 Regression checks for the confirmed cases.
