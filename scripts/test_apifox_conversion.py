import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("conversion", Path(__file__).with_name("convert-jiuyuan-apifox.py"))
conversion = importlib.util.module_from_spec(spec)
spec.loader.exec_module(conversion)


class ConversionTests(unittest.TestCase):
    def test_case_parameters_use_values_and_source_names(self):
        definitions = [dict(id="p1", name="limit", example="10")]
        values = [dict(relatedId="p1", value="25", enable=False),
                  dict(name="deleted", value="x", isDelete=True)]
        self.assertEqual(conversion.parameters(definitions, values),
                         [conversion.pair("limit", "25", False)])

    def test_case_body_and_disabled_scripts_are_preserved(self):
        api = dict(id="a1", method="post", path="/jobs", parameters={},
                   requestBody=dict(type="application/json", examples=[dict(value='{"old":true}')]))
        case = dict(id="c1", name="saved", parameters={}, requestBody=dict(data='{"exact":42}'),
                    postProcessors=[dict(type="customScript", data="pm.test('saved');")])
        result = conversion.request(api, "saved", "folder", "case:c1", {}, ("", ""), case)
        self.assertEqual(result["body"], '{"exact":42}')
        self.assertEqual(result["bodyKind"], "json")
        self.assertEqual(result["url"], "{{baseUrl}}/jobs")
        self.assertFalse(result["scriptsEnabled"])
        self.assertEqual(result["postScript"], "pm.test('saved');")

    def test_common_script_expansion_preserves_content(self):
        library = {"1": dict(content="const value = 42;\n")}
        self.assertEqual(conversion.scripts([dict(type="commonScript", data=[1])], library),
                         library["1"]["content"])
        with self.assertRaises(ValueError):
            conversion.scripts([dict(type="commonScript", data=[2])], library)

    def test_source_identity_is_stable_and_separates_case(self):
        self.assertEqual(conversion.identifier("request", "1"), conversion.identifier("request", "1"))
        self.assertNotEqual(conversion.identifier("request", "1"), conversion.identifier("request", "case:1"))


if __name__ == "__main__":
    unittest.main()
