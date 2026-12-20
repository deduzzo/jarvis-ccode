# Aggiunge al progetto Xcode l'estensione «Riquadro» (widget e Live Activity con il numero delle
# attese). Si può rilanciare: se l'estensione c'è già non cambia niente.
#
#   GEM_HOME=/opt/homebrew/Cellar/cocoapods/1.17.0_1/libexec ruby strumenti/aggiungi_riquadro.rb
require 'xcodeproj'

ios = File.expand_path('../ios', __dir__)
progetto = Xcodeproj::Project.open(File.join(ios, 'Runner.xcodeproj'))
runner = progetto.targets.find { |t| t.name == 'Runner' } or abort 'manca il target Runner'

if progetto.targets.any? { |t| t.name == 'Riquadro' }
  puts 'estensione Riquadro già presente'
  exit 0
end

gruppo = progetto.main_group.find_subpath('Riquadro', true)
gruppo.set_source_tree('<group>')
gruppo.set_path('Riquadro')
riquadro = gruppo.new_reference('Riquadro.swift')
attese = gruppo.new_reference('Attese.swift')
gruppo.new_reference('Info.plist')
gruppo.new_reference('Riquadro.entitlements')

est = progetto.new_target(:app_extension, 'Riquadro', :ios, '16.2', nil, :swift)
est.add_file_references([riquadro, attese])
runner.add_file_references([attese])
%w[WidgetKit SwiftUI].each { |f| est.add_system_framework(f) }

generato = progetto.files.find { |f| f.path == 'Flutter/Generated.xcconfig' } or abort 'manca Generated.xcconfig'

nomi = progetto.build_configurations.map(&:name)
nomi.each do |n|
  next if est.build_configurations.any? { |c| c.name == n }
  nuova = est.add_build_configuration(n, n == 'Debug' ? :debug : :release)
  nuova.build_settings.merge!(est.build_configurations.find { |c| c.name == 'Release' }.build_settings) if n != 'Debug'
end
est.build_configurations.each do |c|
  c.base_configuration_reference = generato
  s = c.build_settings
  s['PRODUCT_BUNDLE_IDENTIFIER'] = 'it.deduzzo.jarvisccode.Riquadro'
  s['PRODUCT_NAME'] = '$(TARGET_NAME)'
  s['INFOPLIST_FILE'] = 'Riquadro/Info.plist'
  s['CODE_SIGN_ENTITLEMENTS'] = 'Riquadro/Riquadro.entitlements'
  s['CODE_SIGN_STYLE'] = 'Automatic'
  s['SWIFT_VERSION'] = '5.0'
  s['IPHONEOS_DEPLOYMENT_TARGET'] = '16.2'
  s['TARGETED_DEVICE_FAMILY'] = '1,2'
  s['SKIP_INSTALL'] = 'YES'
  s['GENERATE_INFOPLIST_FILE'] = 'NO'
  s['LD_RUNPATH_SEARCH_PATHS'] = ['$(inherited)', '@executable_path/Frameworks', '@executable_path/../../Frameworks']
  s['MARKETING_VERSION'] = '$(FLUTTER_BUILD_NAME)'
  s['CURRENT_PROJECT_VERSION'] = '$(FLUTTER_BUILD_NUMBER)'
end

runner.add_dependency(est)
fase = runner.build_phases.find { |f| f.respond_to?(:name) && f.name == 'Embed Foundation Extensions' } or abort 'manca la fase delle estensioni'
voce = fase.add_file_reference(est.product_reference, true)
voce.settings = { 'ATTRIBUTES' => ['RemoveHeadersOnCopy'] }

progetto.save
puts 'estensione Riquadro aggiunta'
