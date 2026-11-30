"""Type stubs for the native module (kept in the same change as the surface)."""

from datetime import datetime
from os import PathLike
from typing import TYPE_CHECKING, Any, final

if TYPE_CHECKING:
    from horismos._ontology import VerificationReport

__version__: str
PROFILE_VERSION: str
BRIDGES: list[str]

class HorismosError(Exception):
    domain_text: str
    suggestion: str | None
    data: dict[str, Any]

class HorismosOntologyError(HorismosError): ...

class HorismosVerificationError(HorismosError):
    report_json: str
    exit_code: int
    report: VerificationReport

class HorismosValidationError(HorismosError):
    constraint: str
    subject: str | None
    class_: str | None
    property: str | None
    value: str | None
    provenance: str | None
    operation: str | None

class HorismosWorkflowError(HorismosError): ...
class HorismosBridgeError(HorismosError): ...
class HorismosToolError(HorismosError): ...

@final
class Ref:
    @property
    def iri(self) -> str: ...
    @property
    def curie(self) -> str: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

@final
class Rule:
    @property
    def iri(self) -> str: ...
    @property
    def curie(self) -> str: ...
    @property
    def priority(self) -> int: ...
    @property
    def explain(self) -> str | None: ...

@final
class Ontology:
    @staticmethod
    def load(
        path: str | PathLike[str],
        imports: list[str | PathLike[str]] = ...,
        allow_incomplete: bool = ...,
        permitted_import_roots: list[str | PathLike[str]] = ...,
    ) -> Ontology: ...
    def verification_payload(self) -> tuple[str, int]: ...
    def namespaces(self) -> dict[str, str]: ...
    def expand(self, term: str) -> str: ...
    def compact(self, iri: str) -> str: ...
    def ref(self, term: str) -> Ref: ...
    def rules(self) -> list[Rule]: ...
    def property_table(self) -> list[tuple[str, str, bool, str | None]]: ...
    def class_table(self) -> list[tuple[str, str, list[str] | None]]: ...

@final
class ProofNode:
    @property
    def rule(self) -> str | None: ...
    @property
    def children(self) -> list[ProofNode]: ...
    @property
    def provenance(self) -> str | None: ...
    def render(self) -> str: ...

@final
class Fact:
    kind: str
    subject: Ref
    property: str | None
    value: Any

@final
class Diff:
    @property
    def added(self) -> list[Fact]: ...
    @property
    def removed(self) -> list[Fact]: ...

@final
class Snapshot:
    def to_bytes(self) -> bytes: ...
    @staticmethod
    def from_bytes(onto: Ontology, data: bytes) -> Snapshot: ...

@final
class World:
    def __init__(self, onto: Ontology) -> None: ...
    def assert_(
        self,
        class_term: str,
        properties: list[tuple[str, Any]],
        subject: str | None = None,
    ) -> Ref: ...
    def assert_with_diff(
        self,
        class_term: str,
        properties: list[tuple[str, Any]],
        subject: str | None = None,
    ) -> tuple[Ref, Diff]: ...
    def retract(self, subject: Ref, property_term: str, value: Any) -> None: ...
    def instances(self, class_term: str) -> list[Ref]: ...
    def query(self, class_term: str, patterns: list[tuple[str, Any]]) -> list[Ref]: ...
    def value(self, subject: Ref, property_term: str) -> Any | None: ...
    def values(self, subject: Ref, property_term: str) -> list[Any]: ...
    def explain(self, subject: Ref, property_term: str) -> ProofNode | None: ...
    def prove(self, subject: Ref, property_term: str, value: Any) -> ProofNode | None: ...
    def snapshot(self) -> Snapshot: ...
    @staticmethod
    def from_snapshot(onto: Ontology, snapshot: Snapshot) -> World: ...
    def diff(self, snapshot: Snapshot) -> Diff: ...

@final
class MockBridge:
    def __init__(
        self,
        id: str,
        perceive: list[tuple[str, str]],
        narrate: list[tuple[str, str]],
    ) -> None: ...
    @property
    def id(self) -> str: ...
    def invocations(self) -> list[tuple[str, str]]: ...

# Present only in a build with the `bridges-jev` feature (the published wheel).
@final
class JevBridge:
    def __init__(
        self,
        transport: str,
        model: str | None,
        api_key: str | None,
        hints: list[tuple[str, str | None, str | None, str | None, bool]],
    ) -> None: ...
    @staticmethod
    def from_env(
        hints: list[tuple[str, str | None, str | None, str | None, bool]],
    ) -> JevBridge: ...
    @property
    def id(self) -> str: ...

# Present only in a build with the `bridges-jev` feature (the published wheel).
@final
class DecisionsBridge:
    def __init__(
        self,
        transport: str,
        label: str,
        model: str,
        base_url: str | None,
        path: str | None,
        auth: str,
        auth_header: str | None,
        key_env: str | None,
        api_key: str | None,
        hints: list[tuple[str, str | None, str | None, str | None, bool]],
        limits: tuple[int | None, tuple[int, int] | None, int | None, float | None, str | None],
        zdr: bool,
    ) -> None: ...
    @property
    def id(self) -> str: ...

# Present only in a build with the `bridges-openrouter` feature (the published wheel).
@final
class OpenRouterBridge:
    def __init__(self, model: str) -> None: ...
    @staticmethod
    def from_env() -> OpenRouterBridge: ...
    @property
    def id(self) -> str: ...

@final
class RunOutcome:
    @property
    def terminal(self) -> str: ...
    @property
    def decision(self) -> tuple[str, Any] | None: ...
    @property
    def fallback_taken(self) -> bool: ...
    @property
    def case(self) -> Ref | None: ...
    @property
    def proof(self) -> ProofNode | None: ...
    @property
    def trace_json(self) -> str: ...
    @property
    def diff(self) -> Diff | None: ...

def check_agent(
    onto: Ontology,
    workflow: str,
    bridges: list[tuple[str, Any]],
) -> None: ...
def run_agent(
    world: World,
    workflow: str,
    bridges: list[tuple[str, Any]],
    text: str,
    run_id: str,
    now: datetime,
    with_diff: bool,
) -> RunOutcome: ...
