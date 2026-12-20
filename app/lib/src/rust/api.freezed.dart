// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'api.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$NotiziaApp {





@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'NotiziaApp()';
}


}

/// @nodoc
class $NotiziaAppCopyWith<$Res>  {
$NotiziaAppCopyWith(NotiziaApp _, $Res Function(NotiziaApp) __);
}


/// Adds pattern-matching-related methods to [NotiziaApp].
extension NotiziaAppPatterns on NotiziaApp {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( NotiziaApp_Collegamento value)?  collegamento,TResult Function( NotiziaApp_Sessioni value)?  sessioni,TResult Function( NotiziaApp_Attese value)?  attese,TResult Function( NotiziaApp_Schermo value)?  schermo,TResult Function( NotiziaApp_Avviso value)?  avviso,TResult Function( NotiziaApp_Progetti value)?  progetti,TResult Function( NotiziaApp_Profili value)?  profili,TResult Function( NotiziaApp_Coordinatore value)?  coordinatore,required TResult orElse(),}){
final _that = this;
switch (_that) {
case NotiziaApp_Collegamento() when collegamento != null:
return collegamento(_that);case NotiziaApp_Sessioni() when sessioni != null:
return sessioni(_that);case NotiziaApp_Attese() when attese != null:
return attese(_that);case NotiziaApp_Schermo() when schermo != null:
return schermo(_that);case NotiziaApp_Avviso() when avviso != null:
return avviso(_that);case NotiziaApp_Progetti() when progetti != null:
return progetti(_that);case NotiziaApp_Profili() when profili != null:
return profili(_that);case NotiziaApp_Coordinatore() when coordinatore != null:
return coordinatore(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( NotiziaApp_Collegamento value)  collegamento,required TResult Function( NotiziaApp_Sessioni value)  sessioni,required TResult Function( NotiziaApp_Attese value)  attese,required TResult Function( NotiziaApp_Schermo value)  schermo,required TResult Function( NotiziaApp_Avviso value)  avviso,required TResult Function( NotiziaApp_Progetti value)  progetti,required TResult Function( NotiziaApp_Profili value)  profili,required TResult Function( NotiziaApp_Coordinatore value)  coordinatore,}){
final _that = this;
switch (_that) {
case NotiziaApp_Collegamento():
return collegamento(_that);case NotiziaApp_Sessioni():
return sessioni(_that);case NotiziaApp_Attese():
return attese(_that);case NotiziaApp_Schermo():
return schermo(_that);case NotiziaApp_Avviso():
return avviso(_that);case NotiziaApp_Progetti():
return progetti(_that);case NotiziaApp_Profili():
return profili(_that);case NotiziaApp_Coordinatore():
return coordinatore(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( NotiziaApp_Collegamento value)?  collegamento,TResult? Function( NotiziaApp_Sessioni value)?  sessioni,TResult? Function( NotiziaApp_Attese value)?  attese,TResult? Function( NotiziaApp_Schermo value)?  schermo,TResult? Function( NotiziaApp_Avviso value)?  avviso,TResult? Function( NotiziaApp_Progetti value)?  progetti,TResult? Function( NotiziaApp_Profili value)?  profili,TResult? Function( NotiziaApp_Coordinatore value)?  coordinatore,}){
final _that = this;
switch (_that) {
case NotiziaApp_Collegamento() when collegamento != null:
return collegamento(_that);case NotiziaApp_Sessioni() when sessioni != null:
return sessioni(_that);case NotiziaApp_Attese() when attese != null:
return attese(_that);case NotiziaApp_Schermo() when schermo != null:
return schermo(_that);case NotiziaApp_Avviso() when avviso != null:
return avviso(_that);case NotiziaApp_Progetti() when progetti != null:
return progetti(_that);case NotiziaApp_Profili() when profili != null:
return profili(_that);case NotiziaApp_Coordinatore() when coordinatore != null:
return coordinatore(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( StatoCollegamento stato,  bool? diretto,  String messaggio)?  collegamento,TResult Function( List<SessioneApp> sessioni)?  sessioni,TResult Function( List<Attesa> attese)?  attese,TResult Function( SchermoApp? schermo)?  schermo,TResult Function( String testo)?  avviso,TResult Function( List<ProgettoApp> progetti)?  progetti,TResult Function( ProfiliApp profili)?  profili,TResult Function( CoordinatoreApp coordinatore)?  coordinatore,required TResult orElse(),}) {final _that = this;
switch (_that) {
case NotiziaApp_Collegamento() when collegamento != null:
return collegamento(_that.stato,_that.diretto,_that.messaggio);case NotiziaApp_Sessioni() when sessioni != null:
return sessioni(_that.sessioni);case NotiziaApp_Attese() when attese != null:
return attese(_that.attese);case NotiziaApp_Schermo() when schermo != null:
return schermo(_that.schermo);case NotiziaApp_Avviso() when avviso != null:
return avviso(_that.testo);case NotiziaApp_Progetti() when progetti != null:
return progetti(_that.progetti);case NotiziaApp_Profili() when profili != null:
return profili(_that.profili);case NotiziaApp_Coordinatore() when coordinatore != null:
return coordinatore(_that.coordinatore);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( StatoCollegamento stato,  bool? diretto,  String messaggio)  collegamento,required TResult Function( List<SessioneApp> sessioni)  sessioni,required TResult Function( List<Attesa> attese)  attese,required TResult Function( SchermoApp? schermo)  schermo,required TResult Function( String testo)  avviso,required TResult Function( List<ProgettoApp> progetti)  progetti,required TResult Function( ProfiliApp profili)  profili,required TResult Function( CoordinatoreApp coordinatore)  coordinatore,}) {final _that = this;
switch (_that) {
case NotiziaApp_Collegamento():
return collegamento(_that.stato,_that.diretto,_that.messaggio);case NotiziaApp_Sessioni():
return sessioni(_that.sessioni);case NotiziaApp_Attese():
return attese(_that.attese);case NotiziaApp_Schermo():
return schermo(_that.schermo);case NotiziaApp_Avviso():
return avviso(_that.testo);case NotiziaApp_Progetti():
return progetti(_that.progetti);case NotiziaApp_Profili():
return profili(_that.profili);case NotiziaApp_Coordinatore():
return coordinatore(_that.coordinatore);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( StatoCollegamento stato,  bool? diretto,  String messaggio)?  collegamento,TResult? Function( List<SessioneApp> sessioni)?  sessioni,TResult? Function( List<Attesa> attese)?  attese,TResult? Function( SchermoApp? schermo)?  schermo,TResult? Function( String testo)?  avviso,TResult? Function( List<ProgettoApp> progetti)?  progetti,TResult? Function( ProfiliApp profili)?  profili,TResult? Function( CoordinatoreApp coordinatore)?  coordinatore,}) {final _that = this;
switch (_that) {
case NotiziaApp_Collegamento() when collegamento != null:
return collegamento(_that.stato,_that.diretto,_that.messaggio);case NotiziaApp_Sessioni() when sessioni != null:
return sessioni(_that.sessioni);case NotiziaApp_Attese() when attese != null:
return attese(_that.attese);case NotiziaApp_Schermo() when schermo != null:
return schermo(_that.schermo);case NotiziaApp_Avviso() when avviso != null:
return avviso(_that.testo);case NotiziaApp_Progetti() when progetti != null:
return progetti(_that.progetti);case NotiziaApp_Profili() when profili != null:
return profili(_that.profili);case NotiziaApp_Coordinatore() when coordinatore != null:
return coordinatore(_that.coordinatore);case _:
  return null;

}
}

}

/// @nodoc


class NotiziaApp_Collegamento extends NotiziaApp {
  const NotiziaApp_Collegamento({required this.stato, this.diretto, required this.messaggio}): super._();
  

 final  StatoCollegamento stato;
 final  bool? diretto;
 final  String messaggio;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_CollegamentoCopyWith<NotiziaApp_Collegamento> get copyWith => _$NotiziaApp_CollegamentoCopyWithImpl<NotiziaApp_Collegamento>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Collegamento&&(identical(other.stato, stato) || other.stato == stato)&&(identical(other.diretto, diretto) || other.diretto == diretto)&&(identical(other.messaggio, messaggio) || other.messaggio == messaggio));
}


@override
int get hashCode => Object.hash(runtimeType,stato,diretto,messaggio);

@override
String toString() {
  return 'NotiziaApp.collegamento(stato: $stato, diretto: $diretto, messaggio: $messaggio)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_CollegamentoCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_CollegamentoCopyWith(NotiziaApp_Collegamento value, $Res Function(NotiziaApp_Collegamento) _then) = _$NotiziaApp_CollegamentoCopyWithImpl;
@useResult
$Res call({
 StatoCollegamento stato, bool? diretto, String messaggio
});




}
/// @nodoc
class _$NotiziaApp_CollegamentoCopyWithImpl<$Res>
    implements $NotiziaApp_CollegamentoCopyWith<$Res> {
  _$NotiziaApp_CollegamentoCopyWithImpl(this._self, this._then);

  final NotiziaApp_Collegamento _self;
  final $Res Function(NotiziaApp_Collegamento) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? stato = null,Object? diretto = freezed,Object? messaggio = null,}) {
  return _then(NotiziaApp_Collegamento(
stato: null == stato ? _self.stato : stato // ignore: cast_nullable_to_non_nullable
as StatoCollegamento,diretto: freezed == diretto ? _self.diretto : diretto // ignore: cast_nullable_to_non_nullable
as bool?,messaggio: null == messaggio ? _self.messaggio : messaggio // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class NotiziaApp_Sessioni extends NotiziaApp {
  const NotiziaApp_Sessioni({required final  List<SessioneApp> sessioni}): _sessioni = sessioni,super._();
  

 final  List<SessioneApp> _sessioni;
 List<SessioneApp> get sessioni {
  if (_sessioni is EqualUnmodifiableListView) return _sessioni;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_sessioni);
}


/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_SessioniCopyWith<NotiziaApp_Sessioni> get copyWith => _$NotiziaApp_SessioniCopyWithImpl<NotiziaApp_Sessioni>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Sessioni&&const DeepCollectionEquality().equals(other._sessioni, _sessioni));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_sessioni));

@override
String toString() {
  return 'NotiziaApp.sessioni(sessioni: $sessioni)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_SessioniCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_SessioniCopyWith(NotiziaApp_Sessioni value, $Res Function(NotiziaApp_Sessioni) _then) = _$NotiziaApp_SessioniCopyWithImpl;
@useResult
$Res call({
 List<SessioneApp> sessioni
});




}
/// @nodoc
class _$NotiziaApp_SessioniCopyWithImpl<$Res>
    implements $NotiziaApp_SessioniCopyWith<$Res> {
  _$NotiziaApp_SessioniCopyWithImpl(this._self, this._then);

  final NotiziaApp_Sessioni _self;
  final $Res Function(NotiziaApp_Sessioni) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? sessioni = null,}) {
  return _then(NotiziaApp_Sessioni(
sessioni: null == sessioni ? _self._sessioni : sessioni // ignore: cast_nullable_to_non_nullable
as List<SessioneApp>,
  ));
}


}

/// @nodoc


class NotiziaApp_Attese extends NotiziaApp {
  const NotiziaApp_Attese({required final  List<Attesa> attese}): _attese = attese,super._();
  

 final  List<Attesa> _attese;
 List<Attesa> get attese {
  if (_attese is EqualUnmodifiableListView) return _attese;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_attese);
}


/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_AtteseCopyWith<NotiziaApp_Attese> get copyWith => _$NotiziaApp_AtteseCopyWithImpl<NotiziaApp_Attese>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Attese&&const DeepCollectionEquality().equals(other._attese, _attese));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_attese));

@override
String toString() {
  return 'NotiziaApp.attese(attese: $attese)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_AtteseCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_AtteseCopyWith(NotiziaApp_Attese value, $Res Function(NotiziaApp_Attese) _then) = _$NotiziaApp_AtteseCopyWithImpl;
@useResult
$Res call({
 List<Attesa> attese
});




}
/// @nodoc
class _$NotiziaApp_AtteseCopyWithImpl<$Res>
    implements $NotiziaApp_AtteseCopyWith<$Res> {
  _$NotiziaApp_AtteseCopyWithImpl(this._self, this._then);

  final NotiziaApp_Attese _self;
  final $Res Function(NotiziaApp_Attese) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? attese = null,}) {
  return _then(NotiziaApp_Attese(
attese: null == attese ? _self._attese : attese // ignore: cast_nullable_to_non_nullable
as List<Attesa>,
  ));
}


}

/// @nodoc


class NotiziaApp_Schermo extends NotiziaApp {
  const NotiziaApp_Schermo({this.schermo}): super._();
  

 final  SchermoApp? schermo;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_SchermoCopyWith<NotiziaApp_Schermo> get copyWith => _$NotiziaApp_SchermoCopyWithImpl<NotiziaApp_Schermo>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Schermo&&(identical(other.schermo, schermo) || other.schermo == schermo));
}


@override
int get hashCode => Object.hash(runtimeType,schermo);

@override
String toString() {
  return 'NotiziaApp.schermo(schermo: $schermo)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_SchermoCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_SchermoCopyWith(NotiziaApp_Schermo value, $Res Function(NotiziaApp_Schermo) _then) = _$NotiziaApp_SchermoCopyWithImpl;
@useResult
$Res call({
 SchermoApp? schermo
});




}
/// @nodoc
class _$NotiziaApp_SchermoCopyWithImpl<$Res>
    implements $NotiziaApp_SchermoCopyWith<$Res> {
  _$NotiziaApp_SchermoCopyWithImpl(this._self, this._then);

  final NotiziaApp_Schermo _self;
  final $Res Function(NotiziaApp_Schermo) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? schermo = freezed,}) {
  return _then(NotiziaApp_Schermo(
schermo: freezed == schermo ? _self.schermo : schermo // ignore: cast_nullable_to_non_nullable
as SchermoApp?,
  ));
}


}

/// @nodoc


class NotiziaApp_Avviso extends NotiziaApp {
  const NotiziaApp_Avviso({required this.testo}): super._();
  

 final  String testo;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_AvvisoCopyWith<NotiziaApp_Avviso> get copyWith => _$NotiziaApp_AvvisoCopyWithImpl<NotiziaApp_Avviso>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Avviso&&(identical(other.testo, testo) || other.testo == testo));
}


@override
int get hashCode => Object.hash(runtimeType,testo);

@override
String toString() {
  return 'NotiziaApp.avviso(testo: $testo)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_AvvisoCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_AvvisoCopyWith(NotiziaApp_Avviso value, $Res Function(NotiziaApp_Avviso) _then) = _$NotiziaApp_AvvisoCopyWithImpl;
@useResult
$Res call({
 String testo
});




}
/// @nodoc
class _$NotiziaApp_AvvisoCopyWithImpl<$Res>
    implements $NotiziaApp_AvvisoCopyWith<$Res> {
  _$NotiziaApp_AvvisoCopyWithImpl(this._self, this._then);

  final NotiziaApp_Avviso _self;
  final $Res Function(NotiziaApp_Avviso) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? testo = null,}) {
  return _then(NotiziaApp_Avviso(
testo: null == testo ? _self.testo : testo // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class NotiziaApp_Progetti extends NotiziaApp {
  const NotiziaApp_Progetti({required final  List<ProgettoApp> progetti}): _progetti = progetti,super._();
  

 final  List<ProgettoApp> _progetti;
 List<ProgettoApp> get progetti {
  if (_progetti is EqualUnmodifiableListView) return _progetti;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_progetti);
}


/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_ProgettiCopyWith<NotiziaApp_Progetti> get copyWith => _$NotiziaApp_ProgettiCopyWithImpl<NotiziaApp_Progetti>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Progetti&&const DeepCollectionEquality().equals(other._progetti, _progetti));
}


@override
int get hashCode => Object.hash(runtimeType,const DeepCollectionEquality().hash(_progetti));

@override
String toString() {
  return 'NotiziaApp.progetti(progetti: $progetti)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_ProgettiCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_ProgettiCopyWith(NotiziaApp_Progetti value, $Res Function(NotiziaApp_Progetti) _then) = _$NotiziaApp_ProgettiCopyWithImpl;
@useResult
$Res call({
 List<ProgettoApp> progetti
});




}
/// @nodoc
class _$NotiziaApp_ProgettiCopyWithImpl<$Res>
    implements $NotiziaApp_ProgettiCopyWith<$Res> {
  _$NotiziaApp_ProgettiCopyWithImpl(this._self, this._then);

  final NotiziaApp_Progetti _self;
  final $Res Function(NotiziaApp_Progetti) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? progetti = null,}) {
  return _then(NotiziaApp_Progetti(
progetti: null == progetti ? _self._progetti : progetti // ignore: cast_nullable_to_non_nullable
as List<ProgettoApp>,
  ));
}


}

/// @nodoc


class NotiziaApp_Profili extends NotiziaApp {
  const NotiziaApp_Profili({required this.profili}): super._();
  

 final  ProfiliApp profili;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_ProfiliCopyWith<NotiziaApp_Profili> get copyWith => _$NotiziaApp_ProfiliCopyWithImpl<NotiziaApp_Profili>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Profili&&(identical(other.profili, profili) || other.profili == profili));
}


@override
int get hashCode => Object.hash(runtimeType,profili);

@override
String toString() {
  return 'NotiziaApp.profili(profili: $profili)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_ProfiliCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_ProfiliCopyWith(NotiziaApp_Profili value, $Res Function(NotiziaApp_Profili) _then) = _$NotiziaApp_ProfiliCopyWithImpl;
@useResult
$Res call({
 ProfiliApp profili
});




}
/// @nodoc
class _$NotiziaApp_ProfiliCopyWithImpl<$Res>
    implements $NotiziaApp_ProfiliCopyWith<$Res> {
  _$NotiziaApp_ProfiliCopyWithImpl(this._self, this._then);

  final NotiziaApp_Profili _self;
  final $Res Function(NotiziaApp_Profili) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? profili = null,}) {
  return _then(NotiziaApp_Profili(
profili: null == profili ? _self.profili : profili // ignore: cast_nullable_to_non_nullable
as ProfiliApp,
  ));
}


}

/// @nodoc


class NotiziaApp_Coordinatore extends NotiziaApp {
  const NotiziaApp_Coordinatore({required this.coordinatore}): super._();
  

 final  CoordinatoreApp coordinatore;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NotiziaApp_CoordinatoreCopyWith<NotiziaApp_Coordinatore> get copyWith => _$NotiziaApp_CoordinatoreCopyWithImpl<NotiziaApp_Coordinatore>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is NotiziaApp_Coordinatore&&(identical(other.coordinatore, coordinatore) || other.coordinatore == coordinatore));
}


@override
int get hashCode => Object.hash(runtimeType,coordinatore);

@override
String toString() {
  return 'NotiziaApp.coordinatore(coordinatore: $coordinatore)';
}


}

/// @nodoc
abstract mixin class $NotiziaApp_CoordinatoreCopyWith<$Res> implements $NotiziaAppCopyWith<$Res> {
  factory $NotiziaApp_CoordinatoreCopyWith(NotiziaApp_Coordinatore value, $Res Function(NotiziaApp_Coordinatore) _then) = _$NotiziaApp_CoordinatoreCopyWithImpl;
@useResult
$Res call({
 CoordinatoreApp coordinatore
});




}
/// @nodoc
class _$NotiziaApp_CoordinatoreCopyWithImpl<$Res>
    implements $NotiziaApp_CoordinatoreCopyWith<$Res> {
  _$NotiziaApp_CoordinatoreCopyWithImpl(this._self, this._then);

  final NotiziaApp_Coordinatore _self;
  final $Res Function(NotiziaApp_Coordinatore) _then;

/// Create a copy of NotiziaApp
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? coordinatore = null,}) {
  return _then(NotiziaApp_Coordinatore(
coordinatore: null == coordinatore ? _self.coordinatore : coordinatore // ignore: cast_nullable_to_non_nullable
as CoordinatoreApp,
  ));
}


}

/// @nodoc
mixin _$PassoAbbinamento {





@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PassoAbbinamento);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
  return 'PassoAbbinamento()';
}


}

/// @nodoc
class $PassoAbbinamentoCopyWith<$Res>  {
$PassoAbbinamentoCopyWith(PassoAbbinamento _, $Res Function(PassoAbbinamento) __);
}


/// Adds pattern-matching-related methods to [PassoAbbinamento].
extension PassoAbbinamentoPatterns on PassoAbbinamento {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( PassoAbbinamento_Codice value)?  codice,TResult Function( PassoAbbinamento_Fatto value)?  fatto,TResult Function( PassoAbbinamento_Errore value)?  errore,required TResult orElse(),}){
final _that = this;
switch (_that) {
case PassoAbbinamento_Codice() when codice != null:
return codice(_that);case PassoAbbinamento_Fatto() when fatto != null:
return fatto(_that);case PassoAbbinamento_Errore() when errore != null:
return errore(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( PassoAbbinamento_Codice value)  codice,required TResult Function( PassoAbbinamento_Fatto value)  fatto,required TResult Function( PassoAbbinamento_Errore value)  errore,}){
final _that = this;
switch (_that) {
case PassoAbbinamento_Codice():
return codice(_that);case PassoAbbinamento_Fatto():
return fatto(_that);case PassoAbbinamento_Errore():
return errore(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( PassoAbbinamento_Codice value)?  codice,TResult? Function( PassoAbbinamento_Fatto value)?  fatto,TResult? Function( PassoAbbinamento_Errore value)?  errore,}){
final _that = this;
switch (_that) {
case PassoAbbinamento_Codice() when codice != null:
return codice(_that);case PassoAbbinamento_Fatto() when fatto != null:
return fatto(_that);case PassoAbbinamento_Errore() when errore != null:
return errore(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String codice)?  codice,TResult Function( String mac)?  fatto,TResult Function( String messaggio)?  errore,required TResult orElse(),}) {final _that = this;
switch (_that) {
case PassoAbbinamento_Codice() when codice != null:
return codice(_that.codice);case PassoAbbinamento_Fatto() when fatto != null:
return fatto(_that.mac);case PassoAbbinamento_Errore() when errore != null:
return errore(_that.messaggio);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String codice)  codice,required TResult Function( String mac)  fatto,required TResult Function( String messaggio)  errore,}) {final _that = this;
switch (_that) {
case PassoAbbinamento_Codice():
return codice(_that.codice);case PassoAbbinamento_Fatto():
return fatto(_that.mac);case PassoAbbinamento_Errore():
return errore(_that.messaggio);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String codice)?  codice,TResult? Function( String mac)?  fatto,TResult? Function( String messaggio)?  errore,}) {final _that = this;
switch (_that) {
case PassoAbbinamento_Codice() when codice != null:
return codice(_that.codice);case PassoAbbinamento_Fatto() when fatto != null:
return fatto(_that.mac);case PassoAbbinamento_Errore() when errore != null:
return errore(_that.messaggio);case _:
  return null;

}
}

}

/// @nodoc


class PassoAbbinamento_Codice extends PassoAbbinamento {
  const PassoAbbinamento_Codice({required this.codice}): super._();
  

 final  String codice;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PassoAbbinamento_CodiceCopyWith<PassoAbbinamento_Codice> get copyWith => _$PassoAbbinamento_CodiceCopyWithImpl<PassoAbbinamento_Codice>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PassoAbbinamento_Codice&&(identical(other.codice, codice) || other.codice == codice));
}


@override
int get hashCode => Object.hash(runtimeType,codice);

@override
String toString() {
  return 'PassoAbbinamento.codice(codice: $codice)';
}


}

/// @nodoc
abstract mixin class $PassoAbbinamento_CodiceCopyWith<$Res> implements $PassoAbbinamentoCopyWith<$Res> {
  factory $PassoAbbinamento_CodiceCopyWith(PassoAbbinamento_Codice value, $Res Function(PassoAbbinamento_Codice) _then) = _$PassoAbbinamento_CodiceCopyWithImpl;
@useResult
$Res call({
 String codice
});




}
/// @nodoc
class _$PassoAbbinamento_CodiceCopyWithImpl<$Res>
    implements $PassoAbbinamento_CodiceCopyWith<$Res> {
  _$PassoAbbinamento_CodiceCopyWithImpl(this._self, this._then);

  final PassoAbbinamento_Codice _self;
  final $Res Function(PassoAbbinamento_Codice) _then;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? codice = null,}) {
  return _then(PassoAbbinamento_Codice(
codice: null == codice ? _self.codice : codice // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PassoAbbinamento_Fatto extends PassoAbbinamento {
  const PassoAbbinamento_Fatto({required this.mac}): super._();
  

 final  String mac;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PassoAbbinamento_FattoCopyWith<PassoAbbinamento_Fatto> get copyWith => _$PassoAbbinamento_FattoCopyWithImpl<PassoAbbinamento_Fatto>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PassoAbbinamento_Fatto&&(identical(other.mac, mac) || other.mac == mac));
}


@override
int get hashCode => Object.hash(runtimeType,mac);

@override
String toString() {
  return 'PassoAbbinamento.fatto(mac: $mac)';
}


}

/// @nodoc
abstract mixin class $PassoAbbinamento_FattoCopyWith<$Res> implements $PassoAbbinamentoCopyWith<$Res> {
  factory $PassoAbbinamento_FattoCopyWith(PassoAbbinamento_Fatto value, $Res Function(PassoAbbinamento_Fatto) _then) = _$PassoAbbinamento_FattoCopyWithImpl;
@useResult
$Res call({
 String mac
});




}
/// @nodoc
class _$PassoAbbinamento_FattoCopyWithImpl<$Res>
    implements $PassoAbbinamento_FattoCopyWith<$Res> {
  _$PassoAbbinamento_FattoCopyWithImpl(this._self, this._then);

  final PassoAbbinamento_Fatto _self;
  final $Res Function(PassoAbbinamento_Fatto) _then;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? mac = null,}) {
  return _then(PassoAbbinamento_Fatto(
mac: null == mac ? _self.mac : mac // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class PassoAbbinamento_Errore extends PassoAbbinamento {
  const PassoAbbinamento_Errore({required this.messaggio}): super._();
  

 final  String messaggio;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$PassoAbbinamento_ErroreCopyWith<PassoAbbinamento_Errore> get copyWith => _$PassoAbbinamento_ErroreCopyWithImpl<PassoAbbinamento_Errore>(this, _$identity);



@override
bool operator ==(Object other) {
  return identical(this, other) || (other.runtimeType == runtimeType&&other is PassoAbbinamento_Errore&&(identical(other.messaggio, messaggio) || other.messaggio == messaggio));
}


@override
int get hashCode => Object.hash(runtimeType,messaggio);

@override
String toString() {
  return 'PassoAbbinamento.errore(messaggio: $messaggio)';
}


}

/// @nodoc
abstract mixin class $PassoAbbinamento_ErroreCopyWith<$Res> implements $PassoAbbinamentoCopyWith<$Res> {
  factory $PassoAbbinamento_ErroreCopyWith(PassoAbbinamento_Errore value, $Res Function(PassoAbbinamento_Errore) _then) = _$PassoAbbinamento_ErroreCopyWithImpl;
@useResult
$Res call({
 String messaggio
});




}
/// @nodoc
class _$PassoAbbinamento_ErroreCopyWithImpl<$Res>
    implements $PassoAbbinamento_ErroreCopyWith<$Res> {
  _$PassoAbbinamento_ErroreCopyWithImpl(this._self, this._then);

  final PassoAbbinamento_Errore _self;
  final $Res Function(PassoAbbinamento_Errore) _then;

/// Create a copy of PassoAbbinamento
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? messaggio = null,}) {
  return _then(PassoAbbinamento_Errore(
messaggio: null == messaggio ? _self.messaggio : messaggio // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
