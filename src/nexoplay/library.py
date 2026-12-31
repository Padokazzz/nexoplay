"""Agrega todas as fontes em uma biblioteca única."""

from __future__ import annotations

from . import sources
from .config import Config
from .demo import demo_games
from .models import SOURCE_LABELS, Game


class Library:
    def __init__(self, config: Config):
        self.config = config
        self.games: list[Game] = []
        self.is_demo = False
        self.refresh()

    def refresh(self) -> None:
        found: list[Game] = []
        for module in sources.ALL:
            try:
                found.extend(module.discover(self.config))
            except Exception:
                # Uma fonte quebrada nunca derruba a central inteira.
                continue
        self.is_demo = self.config.demo_mode or not found
        self.games = demo_games() if self.is_demo else found

    def by_id(self, game_id: str) -> Game | None:
        for game in self.games:
            if game.id == game_id:
                return game
        return None

    def summary(self) -> dict:
        per_source = []
        for source, label in SOURCE_LABELS.items():
            games = [g for g in self.games if g.source == source]
            per_source.append(
                {
                    "source": source,
                    "label": label,
                    "total": len(games),
                    "installed": sum(1 for g in games if g.installed),
                }
            )
        return {
            "demo": self.is_demo,
            "total": len(self.games),
            "installed": sum(1 for g in self.games if g.installed),
            "sources": per_source,
        }
