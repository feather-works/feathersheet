' Offset, Resize, End(xlDown) e End(xlToRight).
'@dados A1 = a | b | c
'@dados A2 = 1
'@dados A3 = 2
'@dados A4 = 3
'@espera F1 = 4
'@espera F2 = 3
'@espera B3 = deslocado
'@espera D6 = 7
'@espera E7 = 7
'@espera F8 = 
'@espera F3 = A1:C4
Sub Teste()
    Range("F1").Value = Range("A1").End(xlDown).Row
    Range("F2").Value = Range("A1").End(xlToRight).Column
    Range("A1").Offset(2, 1).Value = "deslocado"
    Range("D6").Resize(2, 2).Value = 7
    Range("F3").Value = Range("A1").Resize(4, 3).Address(False, False)
End Sub
