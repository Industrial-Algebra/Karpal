# Committed Python source: SMT comment-aware parser fixture (D16).
# Executed only through the typed Python wrapper, which supplies _fx_fail,
# _fx_attempt and _fx_dir. Running this file directly refuses without leaving
# a Python record, so it cannot satisfy a test that requires fresh evidence.
import os
import sys

if "_fx_fail" not in globals() or "_fx_attempt" not in globals() or "_fx_dir" not in globals():
    sys.stderr.write("fixture-failure: smt_parser requires its typed wrapper\n")
    sys.exit(97)


def fail(message):
    """Semantic refusal with the fixture's intended status 3."""
    sys.stderr.write(message + "\n")
    sys.exit(3)


def fx(message):
    """Operational failure routed through the wrapper failure path."""
    _fx_fail(message)


def owned_input(path):
    if not os.path.isabs(path):
        fx("input path is not absolute: " + path)
    if os.path.islink(path):
        fx("input path traverses a symlink: " + path)
    return os.path.realpath(path)


if len(sys.argv) < 2:
    fx("missing script path")
if sys.argv[-1] in ("--version", "-version"):
    _fx_attempt("probe " + sys.argv[-1])
    print("karpal-comment-aware-smt-fixture 1")
    sys.exit(0)
script_path = owned_input(sys.argv[-1])
try:
    with open(script_path, "r", encoding="utf-8") as handle:
        text = handle.read()
except Exception as error:
    fx(str(error))

stripped_lines = []
for line in text.split("\n"):
    out = []
    in_bar = False
    in_string = False
    index = 0
    while index < len(line):
        ch = line[index]
        if in_string:
            out.append(ch)
            if ch == "\\" and index + 1 < len(line):
                index += 1
                out.append(line[index])
            elif ch == '"':
                in_string = False
        elif in_bar:
            out.append(ch)
            if ch == "|":
                in_bar = False
        else:
            if ch == ";":
                break
            if ch == '"':
                in_string = True
                out.append(ch)
            elif ch == "|":
                in_bar = True
                out.append(ch)
            else:
                out.append(ch)
        index += 1
    if in_string or in_bar:
        fail("unterminated literal")
    stripped_lines.append("".join(out))
clean = "\n".join(stripped_lines)

tokens = []
index = 0
while index < len(clean):
    ch = clean[index]
    if ch.isspace():
        index += 1
        continue
    if ch == "(" or ch == ")":
        tokens.append(ch)
        index += 1
        continue
    if ch == "|":
        end = clean.find("|", index + 1)
        if end < 0:
            fail("unterminated quoted symbol")
        tokens.append(clean[index:end + 1])
        index = end + 1
        continue
    if ch == '"':
        end = index + 1
        while end < len(clean):
            if clean[end] == "\\":
                end += 2
                continue
            if clean[end] == '"':
                break
            end += 1
        if end >= len(clean):
            fail("unterminated string")
        tokens.append(clean[index:end + 1])
        index = end + 1
        continue
    end = index
    while end < len(clean) and not clean[end].isspace() and clean[end] not in "()":
        end += 1
    tokens.append(clean[index:end])
    index = end

def parse(position):
    if position >= len(tokens):
        fail("unexpected end of input")
    token = tokens[position]
    if token != "(":
        if token == ")":
            fail("unexpected close paren")
        return token, position + 1
    position += 1
    items = []
    while True:
        if position >= len(tokens):
            fail("unclosed list")
        if tokens[position] == ")":
            return items, position + 1
        item, position = parse(position)
        items.append(item)

expressions = []
position = 0
while position < len(tokens):
    expression, position = parse(position)
    expressions.append(expression)

def boolean_value(expression):
    if expression == "true":
        return True
    if expression == "false":
        return False
    if isinstance(expression, list) and expression:
        head = expression[0]
        if head == "not" and len(expression) == 2:
            return not boolean_value(expression[1])
        if head == "and":
            values = [boolean_value(item) for item in expression[1:]]
            return all(values)
        if head == "or":
            values = [boolean_value(item) for item in expression[1:]]
            return any(values)
    fail("unsupported boolean expression: " + repr(expression))

seen_logic = False
seen_assert = False
all_assertions_true = True
for expression in expressions:
    if not isinstance(expression, list) or not expression:
        fail("unsupported top-level expression")
    head = expression[0]
    if head == "set-logic":
        if len(expression) != 2 or expression[1] != "ALL" or seen_logic:
            fail("unsupported set-logic")
        seen_logic = True
    elif head == "assert":
        if not seen_logic or len(expression) != 2:
            fail("unsupported assert")
        seen_assert = True
        if not boolean_value(expression[1]):
            all_assertions_true = False
    elif head == "check-sat":
        if len(expression) != 1 or not seen_logic or not seen_assert:
            fail("unsupported check-sat")
        if all_assertions_true:
            print("sat")
            print("(model")
            print("  (define-fun x () Int 1)")
            print(")")
        else:
            print("unsat")
        sys.exit(0)
    else:
        fail("unsupported directive: " + repr(head))

fail("missing check-sat")
