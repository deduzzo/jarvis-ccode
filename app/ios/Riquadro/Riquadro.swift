import ActivityKit
import SwiftUI
import WidgetKit

struct Voce: TimelineEntry {
  let date: Date
  let numero: Int?
  let ora: Date?
}

struct Fornitore: TimelineProvider {
  func placeholder(in context: Context) -> Voce { Voce(date: Date(), numero: 3, ora: Date()) }

  func getSnapshot(in context: Context, completion: @escaping (Voce) -> Void) {
    completion(attuale())
  }

  func getTimeline(in context: Context, completion: @escaping (Timeline<Voce>) -> Void) {
    // L'app chiede di ridisegnare quando il numero cambia; ogni mezz'ora si rilegge comunque.
    completion(Timeline(entries: [attuale()], policy: .after(Date().addingTimeInterval(1800))))
  }

  private func attuale() -> Voce {
    let c = ContoAttese.leggi()
    return Voce(date: Date(), numero: c?.numero, ora: c?.ora)
  }
}

private let neon = LinearGradient(colors: [Color(red: 0.24, green: 0.91, blue: 1), Color(red: 0.65, green: 0.42, blue: 1)], startPoint: .topLeading, endPoint: .bottomTrailing)
private let fondo = LinearGradient(colors: [Color(red: 0.09, green: 0.14, blue: 0.29), Color(red: 0.02, green: 0.04, blue: 0.09)], startPoint: .top, endPoint: .bottom)

struct VistaRiquadro: View {
  let voce: Voce

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text("Jarvis CCode").font(.caption2.weight(.semibold)).foregroundStyle(.white.opacity(0.6))
      Spacer(minLength: 0)
      if let n = voce.numero {
        Text("\(n)").font(.system(size: 44, weight: .heavy, design: .rounded)).foregroundStyle(n > 0 ? AnyShapeStyle(neon) : AnyShapeStyle(.white.opacity(0.5)))
        Text(n == 1 ? "ti aspetta" : "ti aspettano").font(.caption).foregroundStyle(.white.opacity(0.8))
        if let ora = voce.ora {
          Text("alle \(ora, style: .time)").font(.caption2).foregroundStyle(.white.opacity(0.45))
        }
      } else {
        Text("Apri l'app per collegarti al Mac").font(.caption).foregroundStyle(.white.opacity(0.7))
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
    .widgetURL(URL(string: "jarvisccode://apri"))
  }
}

struct RiquadroAttese: Widget {
  var body: some WidgetConfiguration {
    StaticConfiguration(kind: "RiquadroAttese", provider: Fornitore()) { voce in
      if #available(iOS 17.0, *) {
        VistaRiquadro(voce: voce).containerBackground(fondo, for: .widget)
      } else {
        VistaRiquadro(voce: voce).padding().background(fondo)
      }
    }
    .configurationDisplayName("Ti aspettano")
    .description("Quante sessioni aspettano te. Solo il numero: niente nomi né comandi.")
    .supportedFamilies([.systemSmall, .accessoryCircular, .accessoryRectangular])
  }
}

@available(iOS 16.2, *)
struct AttivitaAttese: Widget {
  var body: some WidgetConfiguration {
    ActivityConfiguration(for: AtteseAttivita.self) { c in
      HStack {
        Image(systemName: "terminal.fill").foregroundStyle(neon)
        Text(testoAttese(c.state.numero)).font(.headline).foregroundStyle(.white)
        Spacer()
        Text(c.state.ora, style: .time).font(.caption).foregroundStyle(.white.opacity(0.6))
      }
      .padding()
      .activityBackgroundTint(Color(red: 0.04, green: 0.06, blue: 0.13))
    } dynamicIsland: { c in
      DynamicIsland {
        DynamicIslandExpandedRegion(.leading) { Image(systemName: "terminal.fill").foregroundStyle(neon) }
        DynamicIslandExpandedRegion(.center) { Text(testoAttese(c.state.numero)).font(.headline) }
      } compactLeading: {
        Image(systemName: "terminal.fill").foregroundStyle(neon)
      } compactTrailing: {
        Text("\(c.state.numero)").font(.headline)
      } minimal: {
        Text("\(c.state.numero)")
      }
    }
  }
}

@main
struct Riquadri: WidgetBundle {
  var body: some Widget {
    RiquadroAttese()
    if #available(iOS 16.2, *) { AttivitaAttese() }
  }
}
