# Aggiunge al progetto Xcode l'estensione «Notifiche» (decifra le push) e le entitlement
# dell'app. Si può rilanciare: se l'estensione c'è già non cambia niente.
#
#   GEM_HOME=/opt/homebrew/Cellar/cocoapods/1.17.0_1/libexec ruby strumenti/aggiungi_estensione.rb
require 'xcodeproj'

ios = File.expand_path('../ios', __dir__)
progetto = Xcodeproj::Project.open(File.join(ios, 'Runner.xcodeproj'))
runner = progetto.targets.find { |t| t.name == 'Runner' } or abort 'manca il target Runner'

# L'app: entitlement (notifiche e portachiavi condiviso) in tutte le configurazioni.
runner.build_configurations.each do |c|
  c.build_settings['CODE_SIGN_ENTITLEMENTS'] = 'Runner/Runner.entitlements'
end

if progetto.targets.any? { |t| t.name == 'Notifiche' }
  progetto.save
  puts 'estensione Notifiche già presente'
  exit 0
end

gruppo = progetto.main_group.find_subpath('Notifiche', true)
gruppo.set_source_tree('<group>')
gruppo.set_path('Notifiche')
servizio = gruppo.new_reference('NotificationService.swift')
condivisa = gruppo.new_reference('Condivisa.swift')
gruppo.new_reference('Info.plist')
gruppo.new_reference('Notifiche.entitlements')

est = progetto.new_target(:app_extension, 'Notifiche', :ios, '16.0', nil, :swift)
est.add_file_references([servizio, condivisa])
runner.add_file_references([condivisa])

generato = progetto.files.find { |f| f.path == 'Flutter/Generated.xcconfig' } ||
           progetto.main_group.find_subpath('Flutter', false).new_reference('Generated.xcconfig')

# Le stesse configurazioni del progetto (Debug, Release, Profile), con la versione di Flutter.
nomi = progetto.build_configurations.map(&:name)
nomi.each do |n|
  next if est.build_configurations.any? { |c| c.name == n }
  nuova = est.add_build_configuration(n, n == 'Debug' ? :debug : :release)
  nuova.build_settings.merge!(est.build_configurations.find { |c| c.name == 'Release' }.build_settings) if n != 'Debug'
end
est.build_configurations.each do |c|
  c.base_configuration_reference = generato
  s = c.build_settings
  s['PRODUCT_BUNDLE_IDENTIFIER'] = 'it.deduzzo.jarvisccode.Notifiche'
  s['PRODUCT_NAME'] = '$(TARGET_NAME)'
  s['INFOPLIST_FILE'] = 'Notifiche/Info.plist'
  s['CODE_SIGN_ENTITLEMENTS'] = 'Notifiche/Notifiche.entitlements'
  s['CODE_SIGN_STYLE'] = 'Automatic'
  s['SWIFT_VERSION'] = '5.0'
  s['IPHONEOS_DEPLOYMENT_TARGET'] = '16.0'
  s['TARGETED_DEVICE_FAMILY'] = '1,2'
  s['SKIP_INSTALL'] = 'YES'
  s['GENERATE_INFOPLIST_FILE'] = 'NO'
  s['LD_RUNPATH_SEARCH_PATHS'] = ['$(inherited)', '@executable_path/Frameworks', '@executable_path/../../Frameworks']
  s['MARKETING_VERSION'] = '$(FLUTTER_BUILD_NAME)'
  s['CURRENT_PROJECT_VERSION'] = '$(FLUTTER_BUILD_NUMBER)'
end

runner.add_dependency(est)
fase = progetto.new(Xcodeproj::Project::Object::PBXCopyFilesBuildPhase)
fase.name = 'Embed Foundation Extensions'
fase.symbol_dst_subfolder_spec = :plug_ins
fase.dst_path = ''
voce = fase.add_file_reference(est.product_reference, true)
voce.settings = { 'ATTRIBUTES' => ['RemoveHeadersOnCopy'] }
# Prima di «Thin Binary»: dopo, Xcode vede un ciclo fra le fasi di Flutter e l'estensione.
indice = runner.build_phases.index { |f| f.display_name == 'Thin Binary' } || runner.build_phases.size
runner.build_phases.insert(indice, fase)

progetto.save
puts 'estensione Notifiche aggiunta'
