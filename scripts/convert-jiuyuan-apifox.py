import json
import os
from pathlib import Path
import re
import sys
import uuid


PROJECT_ID = 7792127


def identifier(kind, source):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, f"apifox:{PROJECT_ID}:{kind}:{source}"))


def text(value):
    if value is None:
        return ""
    return value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)


def pair(key, value, enabled=True, secret=False, file=False):
    return dict(key=key, value=text(value), enabled=enabled, secret=secret, file=file)


def parameters(definitions, values=None):
    if values is None:
        return [pair(item.get("name", ""), item.get("example", ""), item.get("enable", True),
                     file=item.get("type") == "file") for item in definitions if item.get("name")]
    by_id = {str(item.get("id")): item for item in definitions}
    result = []
    for item in values:
        if item.get("isDelete"):
            continue
        definition = by_id.get(str(item.get("relatedId")), {})
        name = item.get("name") or item.get("relatedName") or definition.get("name")
        if name:
            result.append(pair(name, item.get("value", item.get("example", "")),
                               item.get("enable", True), file=definition.get("type") == "file"))
    return result


def scripts(processors, library, inherited=""):
    result = []
    for processor in processors:
        kind = processor.get("type")
        if kind == "inheritProcessors":
            if inherited:
                result.append(inherited)
        elif kind == "customScript" and isinstance(processor.get("data"), str):
            result.append(processor["data"])
        elif kind == "commonScript":
            for source_id in processor.get("data", []):
                if str(source_id) not in library:
                    raise ValueError(f"Missing common script {source_id}")
                result.append(library[str(source_id)]["content"])
    if inherited and not any(item.get("type") == "inheritProcessors" for item in processors):
        result.insert(0, inherited)
    return "\n\n".join(result)


def request(api, name, folder, source_id, library, inherited, case=None):
    values = case if case is not None else api
    source_parameters = api.get("parameters", {})
    actual_parameters = values.get("parameters", {})
    groups = {kind: parameters(source_parameters.get(kind, []),
                              actual_parameters.get(kind, []) if case is not None else None)
              for kind in ("query", "header", "cookie", "path")}
    path = values.get("path") or api.get("path", "")
    for item in groups["path"]:
        if item["enabled"]:
            path = path.replace("{" + item["key"] + "}", item["value"])
    if not re.match(r"^https?://|^\{\{", path):
        path = "{{baseUrl}}" + ("" if path.startswith("/") else "/") + path
    definition = api.get("requestBody", {})
    body_source = values.get("requestBody", {})
    media_type = body_source.get("type") or definition.get("type", "none")
    body_kind = {"application/json": "json", "none": "none", "multipart/form-data": "multipart",
                 "application/x-www-form-urlencoded": "form"}.get(media_type, "text")
    body = body_source.get("data", "")
    if case is None and definition.get("examples"):
        body = definition["examples"][0].get("value", "")
    headers = groups["header"]
    cookies = "; ".join(item["key"] + "=" + item["value"] for item in groups["cookie"] if item["enabled"])
    if cookies:
        headers.append(pair("Cookie", cookies, secret=True))
    if body_kind == "text" and media_type != "none" and not any(p["key"].lower() == "content-type" for p in headers):
        headers.append(pair("Content-Type", media_type))
    pre = scripts(values.get("preProcessors", []), library, inherited[0])
    post = scripts(values.get("postProcessors", []), library, inherited[1])
    description = api.get("description", "") + f"\n\nApifox 来源：项目 {PROJECT_ID} / 接口 {api['id']}"
    if case is not None:
        description += f" / 请求用例 {case['id']} ({case.get('type', '')})"
    if pre or post:
        description += "\n原始脚本已保留并禁用；需适配 pm/apifox API 后再启用。"
    return dict(id=identifier("request", source_id), name=name, folder=folder,
                method=api["method"].upper(), url=path, description=description,
                query=groups["query"], headers=headers, bodyKind=body_kind, body=text(body),
                form=parameters(definition.get("parameters", []), body_source.get("parameters", []) if case is not None else None),
                auth=dict(kind="none", token="", username="", password="", key="", value="", location="header"),
                timeout=30, redirects=True, preScript=pre, postScript=post, scriptsEnabled=False,
                preScriptKind="javascript", postScriptKind="javascript", scriptDirectory="")


def convert(document, cache, current_environment):
    library = {str(item["id"]): item for item in document["commonScripts"]}
    workspace = dict(version=1, folders=[], folderNames={}, folderParents={}, requests=[], globals=[],
                     environments=[], activeEnvironment="", defaultTimeout=30, defaultRedirects=True)
    counts = dict(interfaces=0, cases=0, scripts=0, commonScripts=len(library), environments=0, variables=0)
    project_settings = document["projectSetting"]
    for variable in document.get("globalVariables", []):
        workspace["globals"].append(pair(variable["name"], variable.get("value", variable.get("initialValue", "")), secret=True))

    def walk(nodes, parent="", inherited=("", "")):
        for node in nodes:
            if "api" in node:
                api = node["api"]
                if api.get("auth", {}).get("type") not in (None, "", "noauth", "inherit"):
                    raise ValueError("Unsupported explicit authentication")
                if api.get("serverId") not in (None, "", "default"):
                    raise ValueError("Unsupported non-default server")
                base = request(api, node["name"], parent, api["id"], library, inherited)
                workspace["requests"].append(base)
                counts["interfaces"] += 1
                for case in api.get("cases", []):
                    converted = request(api, node["name"] + " · " + case["name"], parent,
                                        f"case:{case['id']}", library, (base["preScript"], base["postScript"]), case)
                    converted["parentRequestId"] = base["id"]
                    workspace["requests"].append(converted)
                    counts["cases"] += 1
            else:
                folder = identifier("folder", node["id"])
                workspace["folders"].append(folder)
                workspace["folderNames"][folder] = node["name"]
                if parent:
                    workspace["folderParents"][folder] = parent
                inherited_next = tuple(scripts(node.get(phase, []), library, inherited[index])
                                       for index, phase in enumerate(("preProcessors", "postProcessors")))
                walk(node.get("items", []), folder, inherited_next)

    project_scripts = tuple(scripts(project_settings.get(phase, []), library)
                            for phase in ("preProcessors", "postProcessors"))
    walk(document["apiCollection"], inherited=project_scripts)
    environments = {}
    for environment in cache["Environments"]:
        if environment["projectId"] == PROJECT_ID:
            environments[environment["id"]] = environment
    for environment in environments.values():
        variables, overrides = [], []
        base_url = environment.get("baseUrls", {}).get("default", "")
        variables.append(pair("baseUrl", base_url, secret=True))
        for variable in environment["variables"]:
            initial = variable.get("initialValue", variable.get("value", ""))
            variables.append(pair(variable["name"], initial, secret=True))
            if "value" in variable:
                overrides.append(pair(variable["name"], variable["value"], secret=True))
        env_id = identifier("environment", environment["id"])
        workspace["environments"].append(dict(id=env_id, name=environment["name"], variables=variables, overrides=overrides))
        if environment["id"] == current_environment:
            workspace["activeEnvironment"] = env_id
        counts["variables"] += len(environment["variables"])
    counts["environments"] = len(environments)
    counts["scripts"] = sum(bool(item["preScript"] or item["postScript"]) for item in workspace["requests"])
    assert len({item["id"] for item in workspace["requests"]}) == len(workspace["requests"])
    assert all(item["folder"] in workspace["folders"] for item in workspace["requests"])
    assert workspace["activeEnvironment"]
    return dict(project=dict(id=identifier("project", PROJECT_ID), name="九院项目 · Apifox"), workspace=workspace), counts


def main():
    root = Path(sys.argv[1]).resolve()
    document = json.loads((root / "九院项目.apifox.json").read_text())
    cache = json.loads((root / "decoded.json").read_text())
    settings = json.loads((root / "source/data-storage-common.json").read_text())
    bundle, counts = convert(document, cache, settings.get(f"currentEnvId:project:{PROJECT_ID}"))
    destination = root / "jiuyuan-import.json"
    with os.fdopen(os.open(destination, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as output:
        json.dump([bundle], output, ensure_ascii=False, indent=2)
    script_directory = root / "jiuyuan-common-scripts"
    script_directory.mkdir(mode=0o700, exist_ok=True)
    for script in document["commonScripts"]:
        with os.fdopen(os.open(script_directory / (script["id"] + ".js"), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as output:
            output.write(script["content"])
    print(json.dumps(counts, ensure_ascii=False))


if __name__ == "__main__":
    main()
