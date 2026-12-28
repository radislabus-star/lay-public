pub(crate) fn component_xml(exec_path: &str) -> String {
    let license = include_str!("../../../LICENSE")
        .lines()
        .next()
        .expect("software license has a title");
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<component>
  <name>org.freedesktop.IBus.Lay</name>
  <description>Lay input-method bridge</description>
  <exec>{exec_path} --ibus --managed</exec>
  <version>{}</version>
  <author>radislabus</author>
  <license>{license}</license>
  <homepage>https://github.com/radislabus-star/lay-public</homepage>
  <textdomain>lay</textdomain>
  <engines>
    <engine>
      <name>lay-ime-us</name>
      <language>en</language>
      <license>{license}</license>
      <author>radislabus</author>
      <icon>io.github.radislabus_star.LaySettings</icon>
      <layout>us</layout>
      <longname>Lay IME US</longname>
      <description>Lay IME US input-method bridge</description>
      <rank>50</rank>
    </engine>
    <engine>
      <name>lay-ime-ru</name>
      <language>ru</language>
      <license>{license}</license>
      <author>radislabus</author>
      <icon>io.github.radislabus_star.LaySettings</icon>
      <layout>ru</layout>
      <longname>Lay IME RU</longname>
      <description>Lay IME RU input-method bridge</description>
      <rank>50</rank>
    </engine>
  </engines>
</component>
"#,
        super::args::DISPLAY_VERSION
    )
}

pub(crate) fn component_exec_path() -> String {
    std::env::var("LAY_IBUS_ENGINE_PATH")
        .or_else(|_| std::env::var("HOME").map(|home| format!("{home}/.local/bin/lay-ibus-engine")))
        .unwrap_or_else(|_| "lay-ibus-engine".to_string())
}
