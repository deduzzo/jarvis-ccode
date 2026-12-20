// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'stato.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$Attesa {





@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'Attesa()';
}


}

/// @nodoc
class $AttesaCopyWith<$Res>  {
$AttesaCopyWith(Attesa _, $Res Function(Attesa) __);
}


/// Adds pattern-matching-related methods to [Attesa].
extension AttesaPatterns on Attesa {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( Attesa_Permesso value)?  permesso,TResult Function( Attesa_Domanda value)?  domanda,TResult Function( Attesa_Proposta value)?  proposta,TResult Function( Attesa_Apertura value)?  apertura,TResult Function( Attesa_Revisione value)?  revisione,TResult Function( Attesa_Discussione value)?  discussione,required TResult orElse(),}){
final _that = this;
switch (_that) {
case Attesa_Permesso() when permesso != null:
return permesso(_that);case Attesa_Domanda() when domanda != null:
return domanda(_that);case Attesa_Proposta() when proposta != null:
return proposta(_that);case Attesa_Apertura() when apertura != null:
return apertura(_that);case Attesa_Revisione() when revisione != null:
return revisione(_that);case Attesa_Discussione() when discussione != null:
return discussione(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( Attesa_Permesso value)  permesso,required TResult Function( Attesa_Domanda value)  domanda,required TResult Function( Attesa_Proposta value)  proposta,required TResult Function( Attesa_Apertura value)  apertura,required TResult Function( Attesa_Revisione value)  revisione,required TResult Function( Attesa_Discussione value)  discussione,}){
final _that = this;
switch (_that) {
case Attesa_Permesso():
return permesso(_that);case Attesa_Domanda():
return domanda(_that);case Attesa_Proposta():
return proposta(_that);case Attesa_Apertura():
return apertura(_that);case Attesa_Revisione():
return revisione(_that);case Attesa_Discussione():
return discussione(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( Attesa_Permesso value)?  permesso,TResult? Function( Attesa_Domanda value)?  domanda,TResult? Function( Attesa_Proposta value)?  proposta,TResult? Function( Attesa_Apertura value)?  apertura,TResult? Function( Attesa_Revisione value)?  revisione,TResult? Function( Attesa_Discussione value)?  discussione,}){
final _that = this;
switch (_that) {
case Attesa_Permesso() when permesso != null:
return permesso(_that);case Attesa_Domanda() when domanda != null:
return domanda(_that);case Attesa_Proposta() when proposta != null:
return proposta(_that);case Attesa_Apertura() when apertura != null:
return apertura(_that);case Attesa_Revisione() when revisione != null:
return revisione(_that);case Attesa_Discussione() when discussione != null:
return discussione(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( BigInt richiesta,  BigInt id,  String sessione,  String strumento,  String dettaglio,  bool completo)?  permesso,TResult Function( BigInt richiesta,  BigInt id,  String sessione,  List<DomandaApp> domande)?  domanda,TResult Function( BigInt proposta,  BigInt id,  String sessione,  String testo,  String motivo)?  proposta,TResult Function( BigInt domanda,  String progetto,  String motivo)?  apertura,TResult Function( BigInt revisione,  String progetto,  String revisore,  String motivo)?  revisione,TResult Function( BigInt discussione,  String progetto,  String argomento)?  discussione,required TResult orElse(),}) {final _that = this;
switch (_that) {
case Attesa_Permesso() when permesso != null:
return permesso(_that.richiesta,_that.id,_that.sessione,_that.strumento,_that.dettaglio,_that.completo);case Attesa_Domanda() when domanda != null:
return domanda(_that.richiesta,_that.id,_that.sessione,_that.domande);case Attesa_Proposta() when proposta != null:
return proposta(_that.proposta,_that.id,_that.sessione,_that.testo,_that.motivo);case Attesa_Apertura() when apertura != null:
return apertura(_that.domanda,_that.progetto,_that.motivo);case Attesa_Revisione() when revisione != null:
return revisione(_that.revisione,_that.progetto,_that.revisore,_that.motivo);case Attesa_Discussione() when discussione != null:
return discussione(_that.discussione,_that.progetto,_that.argomento);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( BigInt richiesta,  BigInt id,  String sessione,  String strumento,  String dettaglio,  bool completo)  permesso,required TResult Function( BigInt richiesta,  BigInt id,  String sessione,  List<DomandaApp> domande)  domanda,required TResult Function( BigInt proposta,  BigInt id,  String sessione,  String testo,  String motivo)  proposta,required TResult Function( BigInt domanda,  String progetto,  String motivo)  apertura,required TResult Function( BigInt revisione,  String progetto,  String revisore,  String motivo)  revisione,required TResult Function( BigInt discussione,  String progetto,  String argomento)  discussione,}) {final _that = this;
switch (_that) {
case Attesa_Permesso():
return permesso(_that.richiesta,_that.id,_that.sessione,_that.strumento,_that.dettaglio,_that.completo);case Attesa_Domanda():
return domanda(_that.richiesta,_that.id,_that.sessione,_that.domande);case Attesa_Proposta():
return proposta(_that.proposta,_that.id,_that.sessione,_that.testo,_that.motivo);case Attesa_Apertura():
return apertura(_that.domanda,_that.progetto,_that.motivo);case Attesa_Revisione():
return revisione(_that.revisione,_that.progetto,_that.revisore,_that.motivo);case Attesa_Discussione():
return discussione(_that.discussione,_that.progetto,_that.argomento);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( BigInt richiesta,  BigInt id,  String sessione,  String strumento,  String dettaglio,  bool completo)?  permesso,TResult? Function( BigInt richiesta,  BigInt id,  String sessione,  List<DomandaApp> domande)?  domanda,TResult? Function( BigInt proposta,  BigInt id,  String sessione,  String testo,  String motivo)?  proposta,TResult? Function( BigInt domanda,  String progetto,  String motivo)?  apertura,TResult? Function( BigInt revisione,  String progetto,  String revisore,  String motivo)?  revisione,TResult? Function( BigInt discussione,  String progetto,  String argomento)?  discussione,}) {final _that = this;
switch (_that) {
case Attesa_Permesso() when permesso != null:
return permesso(_that.richiesta,_that.id,_that.sessione,_that.strumento,_that.dettaglio,_that.completo);case Attesa_Domanda() when domanda != null:
return domanda(_that.richiesta,_that.id,_that.sessione,_that.domande);case Attesa_Proposta() when proposta != null:
return proposta(_that.proposta,_that.id,_that.sessione,_that.testo,_that.motivo);case Attesa_Apertura() when apertura != null:
return apertura(_that.domanda,_that.progetto,_that.motivo);case Attesa_Revisione() when revisione != null:
return revisione(_that.revisione,_that.progetto,_that.revisore,_that.motivo);case Attesa_Discussione() when discussione != null:
return discussione(_that.discussione,_that.progetto,_that.argomento);case _:
  return null;

}
}

}

/// @nodoc


class Attesa_Permesso extends Attesa {
  const Attesa_Permesso({required this.richiesta, required this.id, required this.sessione, required this.strumento, required this.dettaglio, required this.completo}): super._();
  

 final  BigInt richiesta;
 final  BigInt id;
 final  String sessione;
 final  String strumento;
 final  String dettaglio;
 final  bool completo;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_PermessoCopyWith<Attesa_Permesso> get copyWith => _$Attesa_PermessoCopyWithImpl<Attesa_Permesso>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Permesso&&(identical(other.richiesta, richiesta) || other.richiesta == richiesta)&&(identical(other.id, id) || other.id == id)&&(identical(other.sessione, sessione) || other.sessione == sessione)&&(identical(other.strumento, strumento) || other.strumento == strumento)&&(identical(other.dettaglio, dettaglio) || other.dettaglio == dettaglio)&&(identical(other.completo, completo) || other.completo == completo));
}


@override
int get hashCode => Object.hash(runtimeType,richiesta,id,sessione,strumento,dettaglio,completo);

@override
String toString() {
  return 'Attesa.permesso(richiesta: $richiesta, id: $id, sessione: $sessione, strumento: $strumento, dettaglio: $dettaglio, completo: $completo)';
}


}

/// @nodoc
abstract mixin class $Attesa_PermessoCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_PermessoCopyWith(Attesa_Permesso value, $Res Function(Attesa_Permesso) _then) = _$Attesa_PermessoCopyWithImpl;
@useResult
$Res call({
 BigInt richiesta, BigInt id, String sessione, String strumento, String dettaglio, bool completo
});




}
/// @nodoc
class _$Attesa_PermessoCopyWithImpl<$Res>
    implements $Attesa_PermessoCopyWith<$Res> {
  _$Attesa_PermessoCopyWithImpl(this._self, this._then);

  final Attesa_Permesso _self;
  final $Res Function(Attesa_Permesso) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? richiesta = null,Object? id = null,Object? sessione = null,Object? strumento = null,Object? dettaglio = null,Object? completo = null,}) {
  return _then(Attesa_Permesso(
richiesta: null == richiesta ? _self.richiesta : richiesta // ignore: cast_nullable_to_non_nullable
as BigInt,id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as BigInt,sessione: null == sessione ? _self.sessione : sessione // ignore: cast_nullable_to_non_nullable
as String,strumento: null == strumento ? _self.strumento : strumento // ignore: cast_nullable_to_non_nullable
as String,dettaglio: null == dettaglio ? _self.dettaglio : dettaglio // ignore: cast_nullable_to_non_nullable
as String,completo: null == completo ? _self.completo : completo // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class Attesa_Domanda extends Attesa {
  const Attesa_Domanda({required this.richiesta, required this.id, required this.sessione, required final  List<DomandaApp> domande}): _domande = domande,super._();
  

 final  BigInt richiesta;
 final  BigInt id;
 final  String sessione;
 final  List<DomandaApp> _domande;
 List<DomandaApp> get domande {
  if (_domande is EqualUnmodifiableListView) return _domande;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_domande);
}


/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_DomandaCopyWith<Attesa_Domanda> get copyWith => _$Attesa_DomandaCopyWithImpl<Attesa_Domanda>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Domanda&&(identical(other.richiesta, richiesta) || other.richiesta == richiesta)&&(identical(other.id, id) || other.id == id)&&(identical(other.sessione, sessione) || other.sessione == sessione)&&const DeepCollectionEquality().equals(other._domande, _domande));
}


@override
int get hashCode => Object.hash(runtimeType,richiesta,id,sessione,const DeepCollectionEquality().hash(_domande));

@override
String toString() {
  return 'Attesa.domanda(richiesta: $richiesta, id: $id, sessione: $sessione, domande: $domande)';
}


}

/// @nodoc
abstract mixin class $Attesa_DomandaCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_DomandaCopyWith(Attesa_Domanda value, $Res Function(Attesa_Domanda) _then) = _$Attesa_DomandaCopyWithImpl;
@useResult
$Res call({
 BigInt richiesta, BigInt id, String sessione, List<DomandaApp> domande
});




}
/// @nodoc
class _$Attesa_DomandaCopyWithImpl<$Res>
    implements $Attesa_DomandaCopyWith<$Res> {
  _$Attesa_DomandaCopyWithImpl(this._self, this._then);

  final Attesa_Domanda _self;
  final $Res Function(Attesa_Domanda) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? richiesta = null,Object? id = null,Object? sessione = null,Object? domande = null,}) {
  return _then(Attesa_Domanda(
richiesta: null == richiesta ? _self.richiesta : richiesta // ignore: cast_nullable_to_non_nullable
as BigInt,id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as BigInt,sessione: null == sessione ? _self.sessione : sessione // ignore: cast_nullable_to_non_nullable
as String,domande: null == domande ? _self._domande : domande // ignore: cast_nullable_to_non_nullable
as List<DomandaApp>,
  ));
}


}

/// @nodoc


class Attesa_Proposta extends Attesa {
  const Attesa_Proposta({required this.proposta, required this.id, required this.sessione, required this.testo, required this.motivo}): super._();
  

 final  BigInt proposta;
 final  BigInt id;
 final  String sessione;
 final  String testo;
 final  String motivo;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_PropostaCopyWith<Attesa_Proposta> get copyWith => _$Attesa_PropostaCopyWithImpl<Attesa_Proposta>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Proposta&&(identical(other.proposta, proposta) || other.proposta == proposta)&&(identical(other.id, id) || other.id == id)&&(identical(other.sessione, sessione) || other.sessione == sessione)&&(identical(other.testo, testo) || other.testo == testo)&&(identical(other.motivo, motivo) || other.motivo == motivo));
}


@override
int get hashCode => Object.hash(runtimeType,proposta,id,sessione,testo,motivo);

@override
String toString() {
  return 'Attesa.proposta(proposta: $proposta, id: $id, sessione: $sessione, testo: $testo, motivo: $motivo)';
}


}

/// @nodoc
abstract mixin class $Attesa_PropostaCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_PropostaCopyWith(Attesa_Proposta value, $Res Function(Attesa_Proposta) _then) = _$Attesa_PropostaCopyWithImpl;
@useResult
$Res call({
 BigInt proposta, BigInt id, String sessione, String testo, String motivo
});




}
/// @nodoc
class _$Attesa_PropostaCopyWithImpl<$Res>
    implements $Attesa_PropostaCopyWith<$Res> {
  _$Attesa_PropostaCopyWithImpl(this._self, this._then);

  final Attesa_Proposta _self;
  final $Res Function(Attesa_Proposta) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? proposta = null,Object? id = null,Object? sessione = null,Object? testo = null,Object? motivo = null,}) {
  return _then(Attesa_Proposta(
proposta: null == proposta ? _self.proposta : proposta // ignore: cast_nullable_to_non_nullable
as BigInt,id: null == id ? _self.id : id // ignore: cast_nullable_to_non_nullable
as BigInt,sessione: null == sessione ? _self.sessione : sessione // ignore: cast_nullable_to_non_nullable
as String,testo: null == testo ? _self.testo : testo // ignore: cast_nullable_to_non_nullable
as String,motivo: null == motivo ? _self.motivo : motivo // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Attesa_Apertura extends Attesa {
  const Attesa_Apertura({required this.domanda, required this.progetto, required this.motivo}): super._();
  

 final  BigInt domanda;
 final  String progetto;
 final  String motivo;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_AperturaCopyWith<Attesa_Apertura> get copyWith => _$Attesa_AperturaCopyWithImpl<Attesa_Apertura>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Apertura&&(identical(other.domanda, domanda) || other.domanda == domanda)&&(identical(other.progetto, progetto) || other.progetto == progetto)&&(identical(other.motivo, motivo) || other.motivo == motivo));
}


@override
int get hashCode => Object.hash(runtimeType,domanda,progetto,motivo);

@override
String toString() {
  return 'Attesa.apertura(domanda: $domanda, progetto: $progetto, motivo: $motivo)';
}


}

/// @nodoc
abstract mixin class $Attesa_AperturaCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_AperturaCopyWith(Attesa_Apertura value, $Res Function(Attesa_Apertura) _then) = _$Attesa_AperturaCopyWithImpl;
@useResult
$Res call({
 BigInt domanda, String progetto, String motivo
});




}
/// @nodoc
class _$Attesa_AperturaCopyWithImpl<$Res>
    implements $Attesa_AperturaCopyWith<$Res> {
  _$Attesa_AperturaCopyWithImpl(this._self, this._then);

  final Attesa_Apertura _self;
  final $Res Function(Attesa_Apertura) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? domanda = null,Object? progetto = null,Object? motivo = null,}) {
  return _then(Attesa_Apertura(
domanda: null == domanda ? _self.domanda : domanda // ignore: cast_nullable_to_non_nullable
as BigInt,progetto: null == progetto ? _self.progetto : progetto // ignore: cast_nullable_to_non_nullable
as String,motivo: null == motivo ? _self.motivo : motivo // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Attesa_Revisione extends Attesa {
  const Attesa_Revisione({required this.revisione, required this.progetto, required this.revisore, required this.motivo}): super._();
  

 final  BigInt revisione;
 final  String progetto;
 final  String revisore;
 final  String motivo;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_RevisioneCopyWith<Attesa_Revisione> get copyWith => _$Attesa_RevisioneCopyWithImpl<Attesa_Revisione>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Revisione&&(identical(other.revisione, revisione) || other.revisione == revisione)&&(identical(other.progetto, progetto) || other.progetto == progetto)&&(identical(other.revisore, revisore) || other.revisore == revisore)&&(identical(other.motivo, motivo) || other.motivo == motivo));
}


@override
int get hashCode => Object.hash(runtimeType,revisione,progetto,revisore,motivo);

@override
String toString() {
  return 'Attesa.revisione(revisione: $revisione, progetto: $progetto, revisore: $revisore, motivo: $motivo)';
}


}

/// @nodoc
abstract mixin class $Attesa_RevisioneCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_RevisioneCopyWith(Attesa_Revisione value, $Res Function(Attesa_Revisione) _then) = _$Attesa_RevisioneCopyWithImpl;
@useResult
$Res call({
 BigInt revisione, String progetto, String revisore, String motivo
});




}
/// @nodoc
class _$Attesa_RevisioneCopyWithImpl<$Res>
    implements $Attesa_RevisioneCopyWith<$Res> {
  _$Attesa_RevisioneCopyWithImpl(this._self, this._then);

  final Attesa_Revisione _self;
  final $Res Function(Attesa_Revisione) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? revisione = null,Object? progetto = null,Object? revisore = null,Object? motivo = null,}) {
  return _then(Attesa_Revisione(
revisione: null == revisione ? _self.revisione : revisione // ignore: cast_nullable_to_non_nullable
as BigInt,progetto: null == progetto ? _self.progetto : progetto // ignore: cast_nullable_to_non_nullable
as String,revisore: null == revisore ? _self.revisore : revisore // ignore: cast_nullable_to_non_nullable
as String,motivo: null == motivo ? _self.motivo : motivo // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Attesa_Discussione extends Attesa {
  const Attesa_Discussione({required this.discussione, required this.progetto, required this.argomento}): super._();
  

 final  BigInt discussione;
 final  String progetto;
 final  String argomento;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Attesa_DiscussioneCopyWith<Attesa_Discussione> get copyWith => _$Attesa_DiscussioneCopyWithImpl<Attesa_Discussione>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Attesa_Discussione&&(identical(other.discussione, discussione) || other.discussione == discussione)&&(identical(other.progetto, progetto) || other.progetto == progetto)&&(identical(other.argomento, argomento) || other.argomento == argomento));
}


@override
int get hashCode => Object.hash(runtimeType,discussione,progetto,argomento);

@override
String toString() {
  return 'Attesa.discussione(discussione: $discussione, progetto: $progetto, argomento: $argomento)';
}


}

/// @nodoc
abstract mixin class $Attesa_DiscussioneCopyWith<$Res> implements $AttesaCopyWith<$Res> {
  factory $Attesa_DiscussioneCopyWith(Attesa_Discussione value, $Res Function(Attesa_Discussione) _then) = _$Attesa_DiscussioneCopyWithImpl;
@useResult
$Res call({
 BigInt discussione, String progetto, String argomento
});




}
/// @nodoc
class _$Attesa_DiscussioneCopyWithImpl<$Res>
    implements $Attesa_DiscussioneCopyWith<$Res> {
  _$Attesa_DiscussioneCopyWithImpl(this._self, this._then);

  final Attesa_Discussione _self;
  final $Res Function(Attesa_Discussione) _then;

/// Create a copy of Attesa
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? discussione = null,Object? progetto = null,Object? argomento = null,}) {
  return _then(Attesa_Discussione(
discussione: null == discussione ? _self.discussione : discussione // ignore: cast_nullable_to_non_nullable
as BigInt,progetto: null == progetto ? _self.progetto : progetto // ignore: cast_nullable_to_non_nullable
as String,argomento: null == argomento ? _self.argomento : argomento // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
