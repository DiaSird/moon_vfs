//! An installer exercising pages, group rules, flags, conditions and file priorities, read
//! and walked as a user would.

use super::*;

const CONFIG: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <moduleName>Test Mod</moduleName>
  <moduleImage path="fomod\header.png"/>
  <requiredInstallFiles>
    <folder source="Core" destination=""/>
  </requiredInstallFiles>
  <installSteps order="Explicit">
    <installStep name="Textures">
      <optionalFileGroups order="Explicit">
        <group name="Size" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="2K">
              <description>Smaller</description>
              <files><folder source="2K" destination="textures"/></files>
              <typeDescriptor><type name="Optional"/></typeDescriptor>
            </plugin>
            <plugin name="4K">
              <description>Sharper</description>
              <image path="images\4k.jpg"/>
              <files><folder source="4K" destination="textures"/></files>
              <conditionFlags><flag name="big">On</flag></conditionFlags>
              <typeDescriptor><type name="Recommended"/></typeDescriptor>
            </plugin>
          </plugins>
        </group>
        <group name="Patches" type="SelectAny">
          <plugins>
            <plugin name="Zeta patch">
              <description/>
              <typeDescriptor>
                <dependencyType>
                  <defaultType name="NotUsable"/>
                  <patterns>
                    <pattern>
                      <dependencies><fileDependency file="Zeta.esp" state="Active"/></dependencies>
                      <type name="Recommended"/>
                    </pattern>
                  </patterns>
                </dependencyType>
              </typeDescriptor>
            </plugin>
            <plugin name="Alpha patch">
              <description/>
              <files><file source="patches\alpha.esp" destination="alpha.esp" priority="0"/></files>
              <typeDescriptor><type name="Optional"/></typeDescriptor>
            </plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
    <installStep name="Only for 4K">
      <visible><flagDependency flag="big" value="On"/></visible>
      <optionalFileGroups>
        <group name="Extras" type="SelectAll">
          <plugins><plugin name="Parallax"><description/><typeDescriptor><type name="Optional"/></typeDescriptor></plugin></plugins>
        </group>
      </optionalFileGroups>
    </installStep>
  </installSteps>
  <conditionalFileInstalls>
    <patterns>
      <pattern>
        <dependencies operator="And"><flagDependency flag="big" value="On"/></dependencies>
        <files><file source="ini\big.ini" destination="Test.ini" priority="2"/></files>
      </pattern>
    </patterns>
  </conditionalFileInstalls>
</config>"#;

/// The config as FOMM's editor writes it: UTF-16 with a byte order mark.
fn utf16_bytes() -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(CONFIG.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

#[test]
fn reads_a_utf16_installer() {
    let config = parse_config(&decode(&utf16_bytes())).unwrap();
    assert_eq!(config.name, "Test Mod");
    assert_eq!(config.image.as_deref(), Some("fomod/header.png"));
    assert_eq!(config.steps.len(), 2);
    let patches = &config.steps[0].groups[1];
    // No `order`: alphabetical, as the schema's default says.
    assert_eq!(patches.choices[0].name, "Alpha patch");
    assert_eq!(config.steps[0].groups[0].choices[1].image.as_deref(), Some("images/4k.jpg"));
    assert_eq!(
        config.required_files[0],
        FileEntry { source: "Core".into(), destination: String::new(), folder: true, priority: 0 }
    );
}

#[test]
fn defaults_rules_and_conditions() {
    let config = parse_config(CONFIG).unwrap();
    let mut wizard = Wizard::new(config.clone(), [("zeta.esp".to_owned(), true)]);
    assert_eq!(wizard.page(), Some(0));
    // Recommended is chosen first; the patch for an active plugin is recommended too.
    assert!(wizard.is_chosen(0, 0, 1) && !wizard.is_chosen(0, 0, 0));
    assert_eq!(wizard.choice_type(0, 1, 1), ChoiceType::Recommended);
    assert!(wizard.is_chosen(0, 1, 1));
    // Exactly one: choosing 2K clears 4K, and the 4K-only page disappears.
    wizard.toggle(0, 0, 0);
    assert!(wizard.is_chosen(0, 0, 0) && !wizard.is_chosen(0, 0, 1));
    assert!(!wizard.has_next());
    wizard.toggle(0, 0, 1);
    assert!(wizard.has_next());
    wizard.next();
    assert_eq!(wizard.page(), Some(1));
    // Select all: fixed.
    assert!(wizard.is_chosen(1, 0, 0));
    wizard.toggle(1, 0, 0);
    assert!(wizard.is_chosen(1, 0, 0));
    assert!(wizard.has_back());

    let plan = wizard.plan();
    let sources: Vec<&str> = plan.iter().map(|f| f.source.as_str()).collect();
    assert_eq!(sources, ["Core", "4K", "ini/big.ini"]);

    // Without the plugin the patch cannot be chosen.
    let wizard = Wizard::new(config, []);
    assert_eq!(wizard.choice_type(0, 1, 1), ChoiceType::NotUsable);
    assert!(!wizard.is_chosen(0, 1, 1));
}

#[test]
fn reads_info() {
    let info = parse_info("<fomod><Name>Mod</Name><Author>Me</Author><Version>1.2</Version></fomod>").unwrap();
    assert_eq!((info.name.as_str(), info.author.as_str(), info.version.as_str()), ("Mod", "Me", "1.2"));
}
