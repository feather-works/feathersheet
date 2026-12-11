' Auditoria: Address(0, 0) (o jeito mais comum nos fóruns) e Address(RowAbsolute:=False, ColumnAbsolute:=False).
'@espera A1 = B3
'@espera A2 = B3:C4
'@espera A3 = B$3
Sub Teste()
    Range("A1").Value = Range("B3").Address(0, 0)
    Range("A2").Value = Range("B3:C4").Address(RowAbsolute:=False, ColumnAbsolute:=False)
    Range("A3").Value = Range("B3").Address(True, False)
End Sub
